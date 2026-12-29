use std::io::{self, BufReader, Read};

use super::*;

fn reader(xml: &str) -> XmlReader<'_> {
    XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default())
}

/// Everything in `xml` in one line: `name(child child)`, characters in quotes, attributes as `@name=value`.
fn shown(xml: &str) -> Result<String, Error> {
    let mut reader = reader(xml);
    let root = reader.root()?;
    let shown = shown_element(&root, &mut reader)?;
    reader.finish()?;
    Ok(shown)
}

fn shown_element(element: &OpenElement, reader: &mut XmlReader<'_>) -> Result<String, Error> {
    let mut children = Vec::new();
    for attribute in &element.attributes {
        children.push(format!("@{}={}", attribute.name, attribute.value));
    }
    while let Some(child) = reader.next_child(element)? {
        children.push(match child {
            XmlChild::Element(child) => shown_element(&child, reader)?,
            XmlChild::Text(text) => format!("{text:?}"),
        });
    }
    Ok(format!("{}({})", element.name, children.join(" ")))
}

fn damage(xml: &str) -> String {
    match shown(xml) {
        Err(Error::Damaged { part, reason }) => {
            assert_eq!(part.as_deref(), Some("a.xml"));
            reason
        }
        other => panic!("not damaged: {other:?}"),
    }
}

#[test]
fn names_go_by_namespace_whatever_the_prefix() {
    let expected = Ok("{urn:x}d(@{urn:x}i=1 @j=2 {urn:x}e())".to_owned());
    assert_eq!(shown(r#"<a:d xmlns:a="urn:x" a:i="1" j="2"><a:e/></a:d>"#), expected);
    assert_eq!(
        shown(r#"<d xmlns="urn:x" xmlns:b="urn:x" b:i="1" j="2"><b:e></b:e></d>"#),
        expected
    );
}

#[test]
fn a_prefix_stands_for_what_its_element_says() {
    let xml = r#"<d xmlns:a="urn:x"><a:e xmlns:a="urn:y"/><a:e/></d>"#;
    assert_eq!(shown(xml), Ok("d({urn:y}e() {urn:x}e())".into()));
}

#[test]
fn characters_between_two_tags_come_in_one_piece() {
    let xml = "<t>Tom &amp; <![CDATA[<Jerry>]]> <!-- and --><?or x?>&#65;&#x42;</t>";
    assert_eq!(shown(xml), Ok(r#"t("Tom & <Jerry> AB")"#.into()));
    assert_eq!(shown("<t>a<b/>c<b/></t>"), Ok(r#"t("a" b() "c" b())"#.into()));
}

#[test]
fn values_and_line_breaks_are_read_as_xml_says() {
    assert_eq!(
        shown("<t v='a&#10;&lt;b\nc'>1\r\n2</t>"),
        Ok("t(@v=a\n<b c \"1\\n2\")".into())
    );
}

#[test]
fn a_part_may_have_a_byte_order_mark_a_declaration_and_blanks_around_the_root() {
    let xml = "\u{feff}<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!-- c --><a/>\n<?pi x?>\n";
    assert_eq!(shown(xml), Ok("a()".into()));
    assert_eq!(shown("<?xml version='1.0'?>\n<a/>"), Ok("a()".into()));
}

#[test]
fn what_is_not_well_formed_is_damaged() {
    assert_eq!(damage(""), "there is no root element");
    assert_eq!(damage("words<a/>"), "there is text before the root element");
    assert_eq!(damage("<a/>words"), "something follows the root element");
    assert_eq!(damage("<a/><b/>"), "something follows the root element");
    assert_eq!(damage("<a><b></b>"), "it ends within an element");
    assert_eq!(damage("<x:a/>"), "the prefix of x:a is not declared");
    assert_eq!(damage("<a x:b='1'/>"), "the prefix of x:b is not declared");
    for xml in ["<a></b>", "<a v='1' v='2'/>", "<a v='&no;'/>", "<a>&#xFFFFFFF;</a>"] {
        assert_ne!(damage(xml), "");
    }
}

#[test]
fn characters_that_xml_does_not_have_are_damage() {
    for xml in [
        "<a>&#1;</a>",
        "<a>\u{1}</a>",
        "<a><![CDATA[\u{1}]]></a>",
        "<a v='&#1;'/>",
        "<a v='\u{1}'/>",
    ] {
        assert_eq!(damage(xml), "XML has no character U+0001", "{xml:?}");
    }
}

#[test]
fn a_tag_with_very_many_attributes_is_read_in_a_moment() {
    let attributes: Vec<_> = (0..200_000).map(|n| format!(" a{n}=''")).collect();
    let part = format!("<a{}/>", attributes.concat());
    // Comparing each with every other would take minutes.
    assert_eq!(reader(&part).root().unwrap().attributes.len(), 200_000);
}

#[test]
fn another_encoding_is_refused_and_never_read_wrongly() {
    assert_eq!(
        damage("<?xml version='1.0' encoding='ISO-8859-1'?><a/>"),
        "its encoding is ISO-8859-1, not UTF-8"
    );
    let latin = b"<a>\xE4</a>";
    let mut xml = XmlReader::from_bytes(latin, "a.xml", &ReadLimits::default());
    let root = xml.root().unwrap();
    assert!(xml.next_child(&root).is_err());
}

#[test]
fn a_document_type_is_not_followed_and_may_declare_nothing() {
    let external = r#"<!DOCTYPE a PUBLIC "-//X//DTD 1.0//EN" "http://example.com/a.dtd"><a/>"#;
    assert_eq!(shown(external), Ok("a()".into()));
    assert_eq!(
        damage(r#"<!DOCTYPE a [<!ENTITY e "boom">]><a>&e;</a>"#),
        "its document type has declarations of its own"
    );
    assert_eq!(
        damage(r#"<!DOCTYPE a SYSTEM "file:///etc/passwd"><a>&e;</a>"#),
        "the entity e is not defined"
    );
}

#[test]
fn elements_are_held_to_the_depth_wherever_they_are() {
    let limits = ReadLimits {
        depth: 3,
        ..ReadLimits::default()
    };
    let read = |xml: &str, capture: bool| {
        let mut reader = XmlReader::from_bytes(xml.as_bytes(), "a.xml", &limits);
        let root = reader.root()?;
        if capture {
            reader.capture(root).map(|unread| unread.raw)
        } else {
            shown_element(&root, &mut reader)
        }
    };
    let (fits, too_deep) = ("<a><b><c/></b><b><c/></b></a>", "<a><b><c><d/></c></b></a>");
    for capture in [false, true] {
        assert!(read(fits, capture).is_ok());
        assert_eq!(read(too_deep, capture), Err(Error::TooLarge(Limit::Depth)));
    }
}

#[test]
fn what_is_held_of_a_part_is_held_to_its_limit() {
    let read = |xml: &str, held, capture: bool| {
        let limits = ReadLimits {
            held,
            ..ReadLimits::default()
        };
        let mut reader = XmlReader::from_bytes(xml.as_bytes(), "a.xml", &limits);
        let root = reader.root()?;
        if capture {
            reader.capture(root).map(|unread| unread.raw)
        } else {
            shown_element(&root, &mut reader)
        }
    };
    // Two elements and an attribute, start tags of 1 and 8 bytes and a text of 3.
    let (xml, held) = (r#"<a><b c="de">fgh</b></a>"#, 3 * ReadLimits::HELD_NAME + 12);
    for capture in [false, true] {
        assert!(read(xml, held, capture).is_ok());
        assert_eq!(read(xml, held - 1, capture), Err(Error::TooLarge(Limit::Held)));
    }
}

#[test]
fn an_element_left_unread_is_an_error_and_not_skipped() {
    let wrong_order = Err(NOT_READ_TO_ITS_END);
    let mut xml = reader("<a><b><c/></b></a>");
    let root = xml.root().unwrap();
    let Ok(Some(XmlChild::Element(_))) = xml.next_child(&root) else {
        panic!("an element")
    };
    assert_eq!(xml.next_child(&root), wrong_order);
    assert_eq!(xml.root().map(Some), Err(NOT_READ_TO_ITS_END));
    assert_eq!(xml.finish(), Err(NOT_READ_TO_ITS_END));
}

#[test]
fn a_captured_element_is_kept_as_written() {
    let written = r"<x:b  i='&lt;1'>a &amp; b<![CDATA[<c>]]><x:d/></x:b >";
    let part = format!(r#"<a xmlns:x="urn:x"><e/>{written}<f/></a>"#);
    let mut xml = reader(&part);
    let root = xml.root().unwrap();
    let Ok(Some(XmlChild::Element(e))) = xml.next_child(&root) else {
        panic!("an element")
    };
    assert_eq!(xml.next_child(&e), Ok(None));
    let Ok(Some(XmlChild::Element(b))) = xml.next_child(&root) else {
        panic!("an element")
    };
    let unread = xml.capture(b).unwrap();
    assert_eq!(unread.raw, r"<x:b  i='&lt;1'>a &amp; b<![CDATA[<c>]]><x:d></x:d></x:b>");
    assert_eq!(unread.name.to_string(), "{urn:x}b");
    assert_eq!(unread.position.to_string(), "a.xml/a[1]/b[2]");
    assert_eq!(unread.elements_before, Some(1));
    assert_eq!(xml.position().to_string(), "a.xml/a[1]");

    let mut inside = XmlReader::inside(&unread).unwrap();
    let again = inside.root().unwrap();
    assert_eq!(
        shown_element(&again, &mut inside),
        Ok(r#"{urn:x}b(@i=<1 "a & b<c>" {urn:x}d())"#.into())
    );
    inside.finish().unwrap();
    let Ok(Some(XmlChild::Element(f))) = xml.next_child(&root) else {
        panic!("an element")
    };
    assert_eq!(f.name.local, "f", "reading goes on after it");
}

#[test]
fn a_default_namespace_holds_inside_a_captured_element() {
    let mut xml = reader(r#"<a xmlns="urn:x"><b/></a>"#);
    let root = xml.root().unwrap();
    let Ok(Some(XmlChild::Element(b))) = xml.next_child(&root) else {
        panic!("an element")
    };
    let unread = xml.capture(b).unwrap();
    let mut inside = XmlReader::inside(&unread).unwrap();
    assert_eq!(inside.root().unwrap().name.to_string(), "{urn:x}b");
}

#[test]
fn only_an_element_handed_out_just_now_can_be_captured() {
    let mut xml = reader("<a>1<b/></a>");
    let root = xml.root().unwrap();
    let kept = root.clone();
    xml.next_child(&root).unwrap();
    assert!(matches!(xml.capture(root), Err(Error::OutOfOrder(_))));
    xml.next_child(&kept).unwrap();
    assert!(matches!(xml.capture(kept), Err(Error::OutOfOrder(_))));
}

#[test]
fn an_element_that_does_not_end_cannot_be_captured() {
    let mut xml = reader("<a><b>");
    let root = xml.root().unwrap();
    assert_eq!(
        xml.capture(root),
        Err(Error::damaged("a.xml", "it ends within an element"))
    );
}

#[test]
fn only_an_element_can_be_read_inside() {
    let mut xml = reader("<a/>");
    xml.root().unwrap();
    let text = Unread::text(UnreadKind::Text, "a".into(), &mut xml);
    assert!(matches!(XmlReader::inside(&text), Err(Error::OutOfOrder(_))));
}

#[test]
fn unread_things_of_one_place_share_what_they_have_in_common() {
    let mut xml = reader(r#"<a xmlns="urn:x"><b/><b/></a>"#);
    let root = xml.root().unwrap();
    let mut captured = Vec::new();
    while let Some(XmlChild::Element(b)) = xml.next_child(&root).unwrap() {
        captured.push(xml.capture(b).unwrap());
    }
    assert!(Arc::ptr_eq(&captured[0].scope, &captured[1].scope));
    assert!(Arc::ptr_eq(&captured[0].name.namespace, &captured[1].name.namespace));
    let (one, other) = (xml.position(), xml.position());
    assert!(Arc::ptr_eq(&one.path, &other.path));
}

#[test]
fn a_reader_shares_only_so_many_namespaces() {
    let many: Vec<_> = (0..100).map(|n| format!(r#"<b xmlns="urn:{n}"/>"#)).collect();
    let part = format!("<a>{}</a>", many.concat());
    let mut xml = reader(&part);
    let root = xml.root().unwrap();
    while let Some(XmlChild::Element(b)) = xml.next_child(&root).unwrap() {
        xml.capture(b).unwrap();
    }
    assert_eq!(xml.uris.len(), SHARED_URIS);
}

#[test]
fn an_error_of_the_source_is_not_taken_for_damage() {
    struct Stopping;
    impl Read for Stopping {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(Error::Stopped.into())
        }
    }
    let mut xml = XmlReader::from_source(BufReader::new(Stopping), "a.xml", &ReadLimits::default());
    assert_eq!(xml.root(), Err(Error::Stopped));
    assert_eq!(format!("{xml:?}"), "XmlReader(a.xml)");
}

#[test]
fn whoever_lets_go_of_what_was_read_can_pass_through_a_part_of_any_length() {
    let children = "<b/>".repeat(100);
    let xml = format!("<a>{children}</a>");
    let limits = ReadLimits {
        held: 3 * ReadLimits::HELD_NAME,
        ..ReadLimits::default()
    };
    let read = |lets_go: bool| {
        let mut reader = XmlReader::from_bytes(xml.as_bytes(), "a.xml", &limits);
        let root = reader.root()?;
        let mut passed = 0;
        while let Some(child) = reader.next_child(&root)? {
            let XmlChild::Element(child) = child else { continue };
            assert_eq!(reader.next_child(&child)?, None);
            passed += 1;
            if lets_go {
                reader.let_go();
            }
        }
        Ok(passed)
    };
    assert_eq!(read(true), Ok(100));
    assert_eq!(read(false), Err(Error::TooLarge(Limit::Held)));
}
