//! Alternate content in lists of all three formats, declared here on small made-up types.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "helpers of tests: a failing one is the intended outcome"
)]

use claudia_office_package::{
    Namespace, ReadLimits, Unread, XmlReader, XmlType, XmlWriter, conservation, xml_choice, xml_type,
};
use claudia_ooxml::namespaces::MC;
use claudia_ooxml::{AlternateContent, AlternateItem, Alternative};

const W: Namespace = Namespace::new("w", "urn:word");
const P: Namespace = Namespace::new("p", "urn:slides");
const S: Namespace = Namespace::new("", "urn:sheet");
const NEW: Namespace = Namespace::new("new", "urn:new").also(&["urn:new:strict"]);
const NEWER: Namespace = Namespace::new("newer", "urn:newer");
const DECLARED: &str = "xmlns:w='urn:word' xmlns:p='urn:slides' xmlns='urn:sheet' xmlns:new='urn:new' \
     xmlns:newer='urn:newer' xmlns:later='urn:later' xmlns:mc='http://schemas.openxmlformats.org/markup-compatibility/2006'";

xml_type! {
    /// Words.
    pub struct Words {
        /// Them.
        text value: String,
    }
}
xml_choice! {
    /// What a run has.
    pub enum RunItem {
        /// Words.
        element Words(Words) = W "t",
        /// Alternate content.
        element Alternate(AlternateContent<RunItem>) = MC "AlternateContent",
    }
}
xml_type! {
    /// A run.
    pub struct Run {
        /// What it has.
        ordered items: RunItem,
    }
}
xml_choice! {
    /// What a slide has.
    pub enum SlideItem {
        /// Words.
        element Shape(Words) = P "sp",
        /// Alternate content.
        element Alternate(AlternateContent<SlideItem>) = MC "AlternateContent",
    }
}
xml_type! {
    /// A slide.
    pub struct Slide {
        /// What it has.
        ordered items: SlideItem,
    }
}
xml_choice! {
    /// What a sheet has.
    pub enum SheetItem {
        /// Words.
        element Control(Words) = S "control",
        /// Alternate content.
        element Alternate(AlternateContent<SheetItem>) = MC "AlternateContent",
    }
}
xml_type! {
    /// A sheet.
    pub struct Sheet {
        /// What it has.
        ordered items: SheetItem,
    }
}
impl AlternateItem for RunItem {
    const UNDERSTOOD: &'static [Namespace] = &[NEW, NEWER];
}
impl AlternateItem for SlideItem {
    const UNDERSTOOD: &'static [Namespace] = &[NEW];
}
impl AlternateItem for SheetItem {
    const UNDERSTOOD: &'static [Namespace] = &[];
}

fn read<T: XmlType>(xml: &str, root: (&Namespace, &str)) -> T {
    XmlReader::from_bytes(xml.as_bytes(), "a.xml", &ReadLimits::default())
        .read_root(root.0, root.1)
        .unwrap()
}

/// The alternate content in a run, of which nothing may be lost.
fn in_run(alternatives: &str) -> AlternateContent<RunItem> {
    let xml = format!("<w:r {DECLARED}><mc:AlternateContent>{alternatives}</mc:AlternateContent></w:r>");
    let lost = conservation::check::<Run>(xml.as_bytes(), (&W, "r"), &[W, MC]).unwrap();
    assert!(lost.is_empty(), "{lost:?}");
    let run: Run = read(&xml, (&W, "r"));
    let Some(RunItem::Alternate(content)) = run.items.into_iter().next() else {
        panic!("alternate content")
    };
    content
}

fn words(items: &[RunItem]) -> Vec<&str> {
    items
        .iter()
        .flat_map(|item| match item {
            RunItem::Words(words) => vec![words.value.as_deref().unwrap()],
            RunItem::Alternate(content) => words_of(content),
            RunItem::Unread(unread) => vec![unread.raw.as_str()],
        })
        .collect()
}

fn words_of(content: &AlternateContent<RunItem>) -> Vec<&str> {
    words(&content.items)
}

fn raw(unread: &[Unread]) -> Vec<&str> {
    unread.iter().map(|unread| unread.raw.as_str()).collect()
}

fn choice(requires: &str) -> Alternative {
    Alternative::Choice {
        requires: requires.to_owned(),
    }
}

/// Must not break: E18.10. The key risk of alternate content: words that stand in a file once for each kind of program
/// come in twice, or not at all.
#[test]
fn must_not_break_exactly_one_alternative_counts() {
    let content = in_run(
        "<mc:Choice Requires='later'><w:t>1</w:t></mc:Choice><mc:Choice Requires='new'><w:t>2</w:t></mc:Choice>\
         <mc:Choice Requires='newer'><w:t>3</w:t></mc:Choice><mc:Fallback><w:t>4</w:t></mc:Fallback>",
    );
    assert_eq!(content.taken, Some(choice("new")));
    assert_eq!(words_of(&content), ["2"]);
    assert_eq!(
        raw(&content.skipped),
        ["<mc:Choice Requires='later'><w:t>1</w:t></mc:Choice>"]
    );
    assert_eq!(
        raw(&content.not_taken),
        [
            "<mc:Choice Requires='newer'><w:t>3</w:t></mc:Choice>",
            "<mc:Fallback><w:t>4</w:t></mc:Fallback>"
        ]
    );
    assert_eq!(content.unread, []);
}

#[test]
fn the_fallback_stands_in_for_choices_that_need_something_unknown() {
    for requires in ["later", "new later", "undeclared", "", " "] {
        let content = in_run(&format!(
            "<mc:Choice Requires='{requires}'><w:t>1</w:t></mc:Choice><mc:Fallback><w:t>2</w:t></mc:Fallback>"
        ));
        assert_eq!(content.taken, Some(Alternative::Fallback), "{requires}");
        assert_eq!(words_of(&content), ["2"]);
        assert_eq!((content.skipped.len(), content.unread.len()), (1, 0));
    }
    let content = in_run("<mc:Choice><w:t>1</w:t></mc:Choice><mc:Fallback><w:t>2</w:t></mc:Fallback>");
    assert_eq!(content.taken, Some(Alternative::Fallback), "nothing says what it needs");
}

#[test]
fn a_choice_counts_when_all_it_needs_is_understood() {
    let content = in_run("<mc:Choice Requires=' new  newer '><w:t>1</w:t></mc:Choice>");
    assert_eq!(content.taken, Some(choice(" new  newer ")));
    assert_eq!(words_of(&content), ["1"]);
    let strict = "<mc:Choice xmlns:x='urn:new:strict' Requires='x'><w:t>1</w:t></mc:Choice>";
    assert_eq!(in_run(strict).taken, Some(choice("x")), "whatever its prefix");
}

#[test]
fn what_nothing_stands_in_for_is_unread() {
    for fallback in ["", "<mc:Fallback/>", "<mc:Fallback> </mc:Fallback>"] {
        let content = in_run(&format!(
            "<mc:Choice Requires='later'><w:t>1</w:t></mc:Choice>{}",
            fallback.trim_matches(' ').replace("> <", "><")
        ));
        assert_eq!(
            raw(&content.unread),
            ["<mc:Choice Requires='later'><w:t>1</w:t></mc:Choice>"]
        );
        assert_eq!((content.items.len(), content.skipped.len()), (0, 0));
    }
    let content = in_run("<mc:Choice Requires='later'/><mc:Choice Requires='undeclared'/><mc:Fallback/>");
    let of = |unread: &[Unread]| {
        unread
            .iter()
            .map(|unread| unread.position.path.last().unwrap().number)
            .collect()
    };
    let (unread, not_taken): (Vec<_>, Vec<_>) = (of(&content.unread), of(&content.not_taken));
    assert_eq!(
        (unread, not_taken),
        (vec![1], vec![2]),
        "its words must not count twice"
    );
    let empty = in_run("<mc:Choice Requires='later'/><mc:Choice Requires='new'/>");
    assert_eq!(
        empty.taken,
        Some(choice("new")),
        "an empty choice says that nothing is shown"
    );
    assert_eq!((empty.skipped.len(), empty.unread.len()), (1, 0));
}

#[test]
fn alternate_content_stands_in_itself() {
    let inner = "<mc:AlternateContent><mc:Choice Requires='newer'><w:t>1</w:t></mc:Choice>\
         <mc:Fallback><w:t>2</w:t></mc:Fallback></mc:AlternateContent>";
    let content = in_run(&format!("<mc:Choice Requires='new'>{inner}<w:t>3</w:t></mc:Choice>"));
    assert_eq!(words_of(&content), ["1", "3"]);
}

#[test]
fn what_is_unknown_in_it_is_kept_in_its_place() {
    let content = in_run(
        "a<w:x/>b<mc:Choice Requires='later'/><mc:Choice Requires='new'>c<w:x/><w:t>1</w:t></mc:Choice><w:y/>d\
         <mc:Fallback/>",
    );
    assert_eq!(raw(&content.unread), ["a", "<w:x></w:x>", "b", "<w:y></w:y>", "d"]);
    assert_eq!(words_of(&content), ["c", "<w:x></w:x>", "1"]);

    let xml =
        format!("<w:r {DECLARED}><mc:AlternateContent new='1'><mc:Fallback old='2'/></mc:AlternateContent></w:r>");
    let run: Run = read(&xml, (&W, "r"));
    let RunItem::Alternate(content) = &run.items[0] else {
        panic!("alternate content")
    };
    assert_eq!(raw(&content.unread), ["1", "2"]);
}

#[test]
fn white_space_in_it_only_lays_out_the_file() {
    let xml = format!(
        "<w:r {DECLARED}><mc:AlternateContent>\n <mc:Choice Requires='new'>\n <w:t>1</w:t>\n </mc:Choice>\n\
         </mc:AlternateContent></w:r>"
    );
    let run: Run = read(&xml, (&W, "r"));
    assert_eq!(words(&run.items), ["1"]);
    let RunItem::Alternate(content) = &run.items[0] else {
        panic!("alternate content")
    };
    assert_eq!(content.unread, []);
}

#[test]
fn a_new_file_gets_only_what_counts() {
    let content =
        in_run("<w:x/><mc:Choice Requires='later'/><mc:Choice Requires='new'><w:t>1</w:t></mc:Choice><mc:Fallback/>");
    let write = |content: &AlternateContent<RunItem>| {
        let mut written = Vec::new();
        let mut xml = XmlWriter::new(&mut written, &[]);
        xml.element(&MC, "AlternateContent", content).unwrap();
        xml.finish().unwrap();
        let written = String::from_utf8(written).unwrap();
        written.split_once("2006\"").unwrap().1.to_owned()
    };
    assert_eq!(
        write(&content),
        "><mc:Choice Requires=\"new\"><w:t xmlns:w=\"urn:word\">1</w:t></mc:Choice></mc:AlternateContent>"
    );
    assert_eq!(
        write(&in_run("<mc:Fallback/>")),
        "><mc:Fallback/></mc:AlternateContent>"
    );
    assert_eq!(write(&in_run("<mc:Choice Requires='later'/>")), "/>");
}

#[test]
fn it_is_read_the_same_way_on_a_slide_and_in_a_sheet() {
    let alternatives = |element: &str| {
        format!(
            "<mc:AlternateContent><mc:Choice Requires='new'><{element}>new</{element}></mc:Choice>\
             <mc:Fallback><{element}>old</{element}></mc:Fallback></mc:AlternateContent>"
        )
    };
    let slide = format!(
        "<p:spTree {DECLARED}>{}<p:sp>last</p:sp></p:spTree>",
        alternatives("p:sp")
    );
    let value: Slide = read(&slide, (&P, "spTree"));
    let [SlideItem::Alternate(content), SlideItem::Shape(_)] = value.items.as_slice() else {
        panic!("alternate content and a shape")
    };
    assert!(matches!(content.items.as_slice(), [SlideItem::Shape(words)] if words.value.as_deref() == Some("new")));

    let sheet = format!("<worksheet {DECLARED}>{}</worksheet>", alternatives("control"));
    let value: Sheet = read(&sheet, (&S, "worksheet"));
    let [SheetItem::Alternate(content)] = value.items.as_slice() else {
        panic!("alternate content")
    };
    assert_eq!(
        content.taken,
        Some(Alternative::Fallback),
        "a format that understands nothing new"
    );
    assert!(matches!(content.items.as_slice(), [SheetItem::Control(words)] if words.value.as_deref() == Some("old")));
}
