use std::io;

use proptest::prelude::*;

use super::*;
use crate::ReadLimits;

const A: Namespace = Namespace::new("a", "urn:a");
const OTHER_A: Namespace = Namespace::new("a", "urn:other");
const DEFAULT: Namespace = Namespace::new("", "urn:default");
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

/// What `write` writes, without the XML declaration.
fn written(namespaces: &[Namespace], write: impl Fn(&mut XmlWriter<'_>) -> Result<(), Error>) -> Result<String, Error> {
    let mut target = Vec::new();
    let mut xml = XmlWriter::new(&mut target, namespaces);
    write(&mut xml)?;
    xml.finish()?;
    let text = String::from_utf8(target).unwrap();
    Ok(text.strip_prefix(HEAD).unwrap().to_owned())
}

#[test]
fn elements_attributes_and_characters_are_written() {
    let text = written(&[A], |xml| {
        xml.start(&A, "d")?;
        xml.attribute(&A, "i", "1")?;
        xml.attribute(&Namespace::NONE, "j", "2")?;
        xml.attribute(&Namespace::XML, "space", "preserve")?;
        xml.start(&A, "e")?;
        xml.end()?;
        xml.text("x")?;
        xml.end()
    });
    assert_eq!(
        text.as_deref(),
        Ok(r#"<a:d xmlns:a="urn:a" a:i="1" j="2" xml:space="preserve"><a:e/>x</a:d>"#)
    );
}

#[test]
fn a_namespace_is_declared_where_it_is_first_needed() {
    let text = written(&[], |xml| {
        xml.start(&A, "d")?;
        xml.start(&Namespace::NONE, "e")?;
        xml.attribute(&A, "i", "1")?;
        xml.end()?;
        xml.start(&Namespace::NONE, "f")?;
        xml.attribute(&OTHER_A, "i", "1")?;
        xml.attribute(&OTHER_A, "j", "1")?;
        xml.end()?;
        xml.end()
    });
    assert_eq!(
        text.as_deref(),
        Ok(r#"<a:d xmlns:a="urn:a"><e a:i="1"/><f xmlns:ns1="urn:other" ns1:i="1" ns1:j="1"/></a:d>"#)
    );
}

#[test]
fn a_default_namespace_names_elements_only() {
    let text = written(&[DEFAULT], |xml| {
        xml.start(&DEFAULT, "d")?;
        xml.attribute(&DEFAULT, "i", "1")?;
        xml.start(&Namespace::NONE, "e")?;
        xml.start(&DEFAULT, "f")?;
        xml.end()?;
        xml.end()?;
        xml.start(&DEFAULT, "g")?;
        xml.end()?;
        xml.end()
    });
    assert_eq!(
        text.as_deref(),
        Ok(r#"<d xmlns="urn:default" xmlns:ns1="urn:default" ns1:i="1"><e xmlns=""><ns1:f/></e><ns1:g/></d>"#)
    );
}

#[test]
fn a_prefix_two_namespaces_prefer_is_declared_once_on_the_root() {
    let table = [
        DEFAULT,
        Namespace::new("", "urn:second"),
        Namespace::NONE,
        Namespace::XML,
        A,
    ];
    let text = written(&table, |xml| {
        xml.start(&DEFAULT, "d")?;
        xml.start(&table[1], "e")?;
        xml.end()?;
        xml.end()
    });
    assert_eq!(
        text.as_deref(),
        Ok(r#"<d xmlns="urn:default" xmlns:a="urn:a"><ns1:e xmlns:ns1="urn:second"/></d>"#)
    );
}

#[test]
fn prefixes_made_up_are_all_different() {
    let text = written(&[A], |xml| {
        xml.start(&OTHER_A, "d")?;
        xml.attribute(&Namespace::new("a", "urn:third"), "i", "1")?;
        xml.end()
    });
    assert_eq!(
        text.as_deref(),
        Ok(r#"<ns1:d xmlns:a="urn:a" xmlns:ns1="urn:other" xmlns:ns2="urn:third" ns2:i="1"/>"#)
    );
}

#[test]
fn what_would_not_be_read_back_is_written_as_a_reference() {
    let text = written(&[], |xml| {
        xml.start(&Namespace::NONE, "t")?;
        xml.attribute(&Namespace::NONE, "v", "<&>\"\t\n\r")?;
        xml.text("<&>\"\t\n\r")?;
        xml.end()
    });
    assert_eq!(
        text.as_deref(),
        Ok("<t v=\"&lt;&amp;&gt;&quot;&#9;&#10;&#13;\">&lt;&amp;&gt;\"\t\n&#13;</t>")
    );
}

#[test]
fn a_character_xml_does_not_have_is_refused() {
    let refused = |text: &str| {
        written(&[], |xml| {
            xml.start(&Namespace::NONE, "t")?;
            xml.text(text)?;
            xml.end()
        })
    };
    assert_eq!(
        refused("a\u{1}"),
        Err(Error::CannotWrite("XML has no character U+0001".into()))
    );
    for (c, holds) in [
        ('\t', true),
        ('\u{1F}', false),
        (' ', true),
        ('\u{D7FF}', true),
        ('\u{E000}', true),
        ('\u{FFFD}', true),
        ('\u{FFFE}', false),
        ('\u{10000}', true),
        ('\u{10FFFF}', true),
    ] {
        assert_eq!(is_xml_character(c), holds, "{c:?}");
        assert_eq!(refused(&c.to_string()).is_ok(), holds);
    }
}

#[test]
fn a_wrong_order_is_refused() {
    fn wrong(write: impl Fn(&mut XmlWriter<'_>) -> Result<(), Error>) {
        let result = written(&[], write);
        assert!(matches!(result, Err(Error::OutOfOrder(_))), "{result:?}");
    }
    wrong(|xml| xml.text("a"));
    wrong(|xml| {
        xml.start(&A, "a")?;
        xml.end()?;
        xml.end()
    });
    wrong(|xml| xml.start(&A, "a"));
    wrong(|xml| {
        xml.start(&A, "a")?;
        xml.text("b")?;
        xml.attribute(&A, "c", "")
    });
}

/// Takes `room` writes, then fails.
#[derive(Debug)]
struct Target<'t> {
    room: usize,
    writes: &'t mut Vec<usize>,
}

impl Write for Target<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.writes.len() == self.room {
            return Err(io::Error::other("the disk is full"));
        }
        self.writes.push(bytes.len());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_long_part_goes_to_its_target_piece_by_piece() {
    let write_long = |room| {
        let mut writes = Vec::new();
        let mut xml = XmlWriter::new(
            Target {
                room,
                writes: &mut writes,
            },
            &[],
        );
        let mut write = || {
            xml.start(&A, "a")?;
            (0..100).try_for_each(|_| xml.text(&"x".repeat(1000)))?;
            xml.end()
        };
        let result = write().and_then(|()| xml.finish());
        (result, writes)
    };
    let (result, writes) = write_long(usize::MAX);
    assert_eq!(result, Ok(()));
    assert_eq!(writes.len(), 4);
    assert!(
        writes[..3]
            .iter()
            .all(|size| (BUFFER_SIZE..BUFFER_SIZE + 1000).contains(size))
    );
    let full = Err(Error::CannotWrite("the disk is full".into()));
    assert_eq!(write_long(1).0, full);
    assert_eq!(write_long(3).0, full);
}

#[test]
fn a_full_buffer_goes_to_its_target_at_once() {
    for (missing, expected) in [(1, 0), (0, 1)] {
        let mut writes = Vec::new();
        let target = Target {
            room: usize::MAX,
            writes: &mut writes,
        };
        let mut xml = XmlWriter::new(target, &[]);
        xml.start(&Namespace::NONE, "a").unwrap();
        let held = HEAD.len() + "<a>".len();
        xml.text(&"x".repeat(BUFFER_SIZE - held - missing)).unwrap();
        drop(xml);
        assert_eq!(writes.len(), expected, "{missing} bytes short of full");
    }
}

#[test]
fn a_writer_shows_its_name() {
    assert_eq!(format!("{:?}", XmlWriter::new(Vec::new(), &[])), "XmlWriter");
}

proptest! {
    #[test]
    fn whatever_is_written_is_read_back(value in any::<String>(), text in any::<String>()) {
        prop_assume!(value.chars().chain(text.chars()).all(is_xml_character));
        prop_assume!(!text.is_empty());
        let mut target = Vec::new();
        let mut xml = XmlWriter::new(&mut target, &[]);
        xml.start(&A, "t")?;
        xml.attribute(&A, "v", &value)?;
        xml.text(&text)?;
        xml.end()?;
        xml.finish()?;
        let mut xml = XmlReader::from_bytes(&target, "a.xml", &ReadLimits::default());
        let root = xml.root()?;
        prop_assert_eq!(&root.attributes[0].value, &value);
        prop_assert_eq!(xml.next_child(&root)?, Some(XmlChild::Text(text)));
    }

    #[test]
    fn no_bytes_make_the_reader_panic(bytes in proptest::collection::vec(prop_oneof![
        Just(b"<a>".to_vec()), Just(b"</a>".to_vec()), Just(b"<a b='".to_vec()), Just(b"'/>".to_vec()),
        Just(b"&amp;".to_vec()), Just(b"&#x".to_vec()), Just(b"<![CDATA[".to_vec()), Just(b"]]>".to_vec()),
        Just(b"<!DOCTYPE a [".to_vec()), Just(b" xmlns:a='u'".to_vec()), Just(b"<a:a".to_vec()),
        any::<Vec<u8>>(),
    ], 0..12)) {
        let bytes = bytes.concat();
        let mut xml = XmlReader::from_bytes(&bytes, "a.xml", &ReadLimits::default());
        if let Ok(root) = xml.root() {
            let _ = xml.capture(root).map(|unread| {
                // Whatever was captured can be read again.
                let mut inside = XmlReader::inside(&unread).unwrap();
                let root = inside.root().unwrap();
                inside.capture(root).unwrap();
            });
        }
    }
}
