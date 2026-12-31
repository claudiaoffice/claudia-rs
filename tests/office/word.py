"""The small Word files of `tests/office/docx`: what each has in it. Written by `make.py`."""

from dataclasses import dataclass, field

from package import Part, repeated, stored, write

DECLARATION = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
CONTENT_TYPES = "http://schemas.openxmlformats.org/package/2006/content-types"
PACKAGE_RELATIONSHIPS = "http://schemas.openxmlformats.org/package/2006/relationships"
OFFICE = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
WORD = "application/vnd.openxmlformats-officedocument.wordprocessingml"
MAIN = "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
DRAWING = "http://schemas.openxmlformats.org/drawingml/2006"
NAMESPACES = {
    "w": MAIN,
    "r": OFFICE,
    "mc": "http://schemas.openxmlformats.org/markup-compatibility/2006",
    "wp": f"{DRAWING}/wordprocessingDrawing",
    "a": f"{DRAWING}/main",
    "pic": f"{DRAWING}/picture",
    "wps": "http://schemas.microsoft.com/office/word/2010/wordprocessingShape",
    "v": "urn:schemas-microsoft-com:vml",
    "o": "urn:schemas-microsoft-com:office:office",
    "m": "http://schemas.openxmlformats.org/officeDocument/2006/math",
}
STRICT = {
    MAIN: "http://purl.oclc.org/ooxml/wordprocessingml/main",
    OFFICE: "http://purl.oclc.org/ooxml/officeDocument/relationships",
}


@dataclass
class WordFile:
    """What a file has beside its text: parts by the last word of their relationship's type."""

    body: str
    parts: dict[str, str] = field(default_factory=dict)
    links: dict[str, tuple[str, str]] = field(default_factory=dict)
    macros: bytes | None = None
    main_type: str = f"{WORD}.document.main+xml"
    pages: str = ""

    def package_parts(self) -> list[Part]:
        types = [
            ("Default", 'Extension="rels"', "application/vnd.openxmlformats-package.relationships+xml"),
            ("Default", 'Extension="xml"', "application/xml"),
            ("Override", 'PartName="/word/document.xml"', self.main_type),
        ]
        relationships = []
        parts = []
        for number, (name, content) in enumerate(self.parts.items(), 1):
            kind = name.rstrip("0123456789")
            types.append(("Override", f'PartName="/word/{name}.xml"', f"{WORD}.{kind}+xml"))
            relationships.append((f"rId{number}", f"{OFFICE}/{kind}", f"{name}.xml", False))
            parts.append(stored(f"word/{name}.xml", (DECLARATION + content).encode()))
        for name, (kind, address) in self.links.items():
            relationships.append((name, f"{OFFICE}/{kind}", address, True))
        if self.macros is not None:
            types.append(("Default", 'Extension="bin"', "application/vnd.ms-office.vbaProject"))
            microsoft = "http://schemas.microsoft.com/office/2006/relationships"
            relationships.append(("rIdMacros", f"{microsoft}/vbaProject", "vbaProject.bin", False))
            parts.append(stored("word/vbaProject.bin", self.macros))
        main = [("rId1", f"{OFFICE}/officeDocument", "word/document.xml", False)]
        content_types = "".join(f'<{tag} {what} ContentType="{kind}"/>' for tag, what, kind in types)
        return [
            _xml("[Content_Types].xml", f'<Types xmlns="{CONTENT_TYPES}">{content_types}</Types>'),
            _xml("_rels/.rels", _relationships(main)),
            _xml("word/document.xml", root("document", f"<w:body>{self.body}{section(self)}</w:body>")),
            *([_xml("word/_rels/document.xml.rels", _relationships(relationships))] if relationships else []),
            *parts,
        ]


def _xml(name: str, content: str) -> Part:
    return stored(name, (DECLARATION + content).encode())


def _relationships(found: list[tuple[str, str, str, bool]]) -> str:
    inside = ""
    for name, kind, target, is_outside in found:
        mode = ' TargetMode="External"' if is_outside else ""
        inside += f'<Relationship Id="{name}" Type="{kind}" Target="{target}"{mode}/>'
    return f'<Relationships xmlns="{PACKAGE_RELATIONSHIPS}">{inside}</Relationships>'


def section(file: WordFile) -> str:
    references = "".join(
        f'<w:{name.rstrip("0123456789")}Reference w:type="default" r:id="rId{number}"/>'
        for number, name in enumerate(file.parts, 1)
        if name.startswith(("header", "footer"))
    )
    return f"<w:sectPr>{references}{file.pages or pages()}</w:sectPr>"


def pages(width: int = 11906, height: int = 16838, upright: int = 1440, beside: int = 1440, gutter: int = 0) -> str:
    """The size and the margins of pages, in twentieths of a point: 1440 are an inch."""
    turned = ' w:orient="landscape"' if width > height else ""
    margins = f'w:top="{upright}" w:right="{beside}" w:bottom="{upright}" w:left="{beside}"'
    return (
        f'<w:pgSz w:w="{width}" w:h="{height}"{turned}/>'
        f'<w:pgMar {margins} w:header="708" w:footer="708" w:gutter="{gutter}"/>'
    )


def root(name: str, content: str) -> str:
    declared = " ".join(f'xmlns:{prefix}="{uri}"' for prefix, uri in NAMESPACES.items())
    return f"<w:{name} {declared}>{content}</w:{name}>"


def run(words: str, look: str = "", tag: str = "t") -> str:
    properties = f"<w:rPr>{look}</w:rPr>" if look else ""
    return f'<w:r>{properties}<w:{tag} xml:space="preserve">{words}</w:{tag}></w:r>'


def paragraph(*content: str, properties: str = "") -> str:
    """A paragraph of runs, or of words where no element begins."""
    runs = "".join(piece if piece.startswith("<") else run(piece) for piece in content)
    return f"<w:p>{f'<w:pPr>{properties}</w:pPr>' if properties else ''}{runs}</w:p>"


def table(*rows: tuple[str, ...]) -> str:
    grid = "".join('<w:gridCol w:w="3000"/>' for _ in rows[0])
    cells = [
        "".join(f"<w:tc><w:tcPr/>{cell if cell[0] == '<' else paragraph(cell)}</w:tc>" for cell in r) for r in rows
    ]
    inside = "".join(f"<w:tr>{row}</w:tr>" for row in cells)
    return f'<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr><w:tblGrid>{grid}</w:tblGrid>{inside}</w:tbl>'


def change(kind: str, number: int, content: str, author: str = "Ben") -> str:
    return f'<w:{kind} w:id="{number}" w:author="{author}" w:date="2026-12-01T09:00:00Z">{content}</w:{kind}>'


def tracked_mark(kind: str, number: int) -> str:
    return f'<w:rPr><w:{kind} w:id="{number}" w:author="Ben" w:date="2026-12-01T09:00:00Z"/></w:rPr>'


def field_mark(kind: str, inside: str = "") -> str:
    return f'<w:r><w:fldChar w:fldCharType="{kind}">{inside}</w:fldChar></w:r>'


def complex_field(code: str, result: str, form: str = "") -> str:
    """A field; its code may be elements, such as a field of its own."""
    code = code if code.startswith("<") else run(code, tag="instrText")
    form = f"<w:ffData>{form}</w:ffData>" if form else ""
    return field_mark("begin", form) + code + field_mark("separate") + result + field_mark("end")


def note_reference(kind: str, number: int) -> str:
    return f'<w:r><w:{kind}Reference w:id="{number}"/></w:r>'


def notes(kind: str, words: list[str]) -> str:
    """The part with the notes, the first two of which are the lines Word draws above them."""
    lines = "".join(
        f'<w:{kind} w:type="{name}" w:id="{number}"><w:p><w:r><w:{name}/></w:r></w:p></w:{kind}>'
        for number, name in ((-1, "separator"), (0, "continuationSeparator"))
    )
    own = "".join(
        f'<w:{kind} w:id="{number}">{paragraph(f"<w:r><w:{kind}Ref/></w:r>", text)}</w:{kind}>'
        for number, text in enumerate(words, 1)
    )
    return root(f"{kind}s", lines + own)


def comments(words: list[str]) -> str:
    inside = "".join(
        f'<w:comment w:id="{number}" w:author="Ben" w:initials="B">{paragraph(text)}</w:comment>'
        for number, text in enumerate(words)
    )
    return root("comments", inside)


def content_control(content: str, properties: str = "") -> str:
    return f"<w:sdt><w:sdtPr>{properties}</w:sdtPr><w:sdtContent>{content}</w:sdtContent></w:sdt>"


def text_box(content: str) -> str:
    """A text box as Word writes it: once for Word 2010 and later, once more for older programs."""
    inside = f"<w:txbxContent>{content}</w:txbxContent>"
    frame = '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>'
    size = '<a:xfrm><a:off x="0" y="0"/><a:ext cx="1800000" cy="720000"/></a:xfrm>'
    shape = f'<wps:cNvSpPr txBox="1"/><wps:spPr>{size}{frame}</wps:spPr><wps:txbx>{inside}</wps:txbx><wps:bodyPr/>'
    graphic = f'<a:graphicData uri="{NAMESPACES["wps"]}"><wps:wsp>{shape}</wps:wsp></a:graphicData>'
    drawing = (
        '<w:drawing><wp:inline><wp:extent cx="1800000" cy="720000"/><wp:docPr id="1" name="Text Box 1"/>'
        f"<a:graphic>{graphic}</a:graphic></wp:inline></w:drawing>"
    )
    old = f'<w:pict><v:shape style="width:142pt;height:57pt"><v:textbox>{inside}</v:textbox></v:shape></w:pict>'
    return (
        f'<w:r><mc:AlternateContent><mc:Choice Requires="wps">{drawing}</mc:Choice>'
        f"<mc:Fallback>{old}</mc:Fallback></mc:AlternateContent></w:r>"
    )


def linked_picture() -> str:
    size = '<a:xfrm><a:off x="0" y="0"/><a:ext cx="900000" cy="900000"/></a:xfrm>'
    shape = f'<pic:spPr>{size}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>'
    picture = (
        '<pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="Picture 1"/><pic:cNvPicPr/></pic:nvPicPr>'
        f'<pic:blipFill><a:blip r:link="rIdPicture"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>{shape}'
        "</pic:pic>"
    )
    graphic = f'<a:graphicData uri="{DRAWING}/picture">{picture}</a:graphicData>'
    return (
        '<w:r><w:drawing><wp:inline><wp:extent cx="900000" cy="900000"/><wp:docPr id="1" name="Picture 1"/>'
        f"<a:graphic>{graphic}</a:graphic></wp:inline></w:drawing></w:r>"
    )


def drop_down(chosen: int, *entries: str) -> str:
    listed = "".join(f'<w:listEntry w:val="{entry}"/>' for entry in entries)
    form = f'<w:name w:val="Choice"/><w:enabled/><w:ddList><w:result w:val="{chosen}"/>{listed}</w:ddList>'
    return complex_field(" FORMDROPDOWN ", "", form)


NOON = "Meet me at noon"
STYLES = root(
    "styles",
    '<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>'
    '<w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/>'
    '<w:pPr><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:sz w:val="32"/></w:rPr></w:style>',
)
# LibreOffice names its default style Normal and does not mark it as the default.
STYLES_OF_LIBREOFFICE = root(
    "styles",
    '<w:docDefaults><w:rPrDefault><w:rPr><w:sz w:val="24"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults>'
    '<w:style w:type="paragraph" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/>'
    '<w:pPr><w:widowControl w:val="false"/><w:bidi w:val="0"/></w:pPr><w:rPr><w:sz w:val="24"/></w:rPr></w:style>',
)
NUMBERING = root(
    "numbering",
    '<w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="singleLevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/>'
    '<w:numFmt w:val="bullet"/><w:lvlText w:val="-"/><w:lvlJc w:val="left"/></w:lvl></w:abstractNum>'
    '<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>',
)
IN_LIST = '<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>'


def _text_box_beside_words() -> str:
    return paragraph("Before the box.", text_box(paragraph(NOON)), "After the box.")


def _tracked_changes() -> str:
    moved_from = '<w:moveFromRangeStart w:id="20" w:author="Ben" w:name="move1"/>'
    moved_to = '<w:moveToRangeStart w:id="21" w:author="Ben" w:name="move1"/>'
    row = "<w:tr><w:trPr>{}</w:trPr><w:tc><w:tcPr/>{}</w:tc></w:tr>"
    deleted_row = row.format(change("del", 30, ""), paragraph(change("del", 31, run("old row", tag="delText"))))
    new_row = row.format(change("ins", 32, ""), paragraph(change("ins", 33, run("new row"))))
    rows = '<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid>' + deleted_row + new_row + "</w:tbl>"
    return "".join(
        (
            paragraph("Say ", change("del", 1, run("old", tag="delText")), change("ins", 2, run("new")), " words."),
            paragraph("First half,", properties=tracked_mark("del", 3)),
            paragraph(" second half."),
            paragraph(moved_from, change("moveFrom", 4, run("moved")), '<w:moveFromRangeEnd w:id="20"/>', "stays"),
            paragraph(moved_to, change("moveTo", 5, run("moved")), '<w:moveToRangeEnd w:id="21"/>'),
            paragraph(run("now bold", f"<w:b/>{change('rPrChange', 6, '<w:rPr/>')}")),
            rows,
            paragraph("End."),
        )
    )


def _fields() -> str:
    inner = complex_field(" DOCPROPERTY Hidden ", run("hidden in the code"))
    nested = run(" IF ", tag="instrText") + inner + run(' = "1" "a" "b" ', tag="instrText")
    contents = field_mark("begin") + run(' TOC \\o "1-3" ', tag="instrText") + field_mark("separate")
    return "".join(
        (
            paragraph(
                "Page ",
                complex_field(" PAGE ", run("7")),
                " of ",
                '<w:fldSimple w:instr=" NUMPAGES "><w:r><w:t>9</w:t></w:r></w:fldSimple>',
            ),
            paragraph("It is ", complex_field(nested, run("so")), "."),
            paragraph(contents, "First chapter"),
            paragraph("Second chapter", field_mark("end")),
            paragraph("Colour: ", drop_down(1, "red", "green")),
            paragraph(
                "An entry",
                field_mark("begin"),
                run(' XE "Entry" ', tag="instrText"),
                field_mark("end"),
                " for the index.",
            ),
        )
    )


def _content_controls() -> str:
    cell = f"<w:tc><w:tcPr/>{content_control(paragraph('In a cell'))}</w:tc>"
    around_cell = content_control(f"<w:tc><w:tcPr/>{paragraph('Around a cell')}</w:tc>")
    around_row = content_control(f"<w:tr><w:tc><w:tcPr/>{paragraph('Around a row')}</w:tc></w:tr>")
    grid = '<w:tblPr/><w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid>'
    rows = f"<w:tbl>{grid}<w:tr>{cell}{around_cell}</w:tr>{around_row}</w:tbl>"
    return "".join(
        (
            content_control(
                paragraph("Around a paragraph") + content_control(paragraph("Twice inside")), '<w:alias w:val="Title"/>'
            ),
            paragraph("Around ", content_control(run("a run")), "."),
            rows,
            paragraph(content_control(run("Click here to enter text."), "<w:showingPlcHdr/>")),
        )
    )


def _special_characters() -> str:
    special = (
        "<w:r><w:t>no</w:t><w:noBreakHyphen/><w:t>break, soft</w:t><w:softHyphen/><w:t>hyphen,</w:t>"
        "<w:tab/><w:t>tab,</w:t>"
        '<w:br/><w:t>line,</w:t><w:cr/><w:t>return,</w:t><w:br w:type="page"/><w:sym w:font="Wingdings" w:char="F04A"/>'
        '<w:sym w:font="Arial" w:char="20AC"/></w:r>'
    )
    trimmed = '<w:r><w:t> not kept </w:t></w:r><w:r><w:t xml:space="preserve"> kept </w:t></w:r>'
    link = '<w:hyperlink r:id="rIdLink">' + run("a link") + "</w:hyperlink>"
    return paragraph(special) + paragraph("[", trimmed, "]") + paragraph("To ", link, ".")


def _letter_of_libreoffice() -> str:
    """Plain paragraphs, each with properties that say nothing beyond what is so anyway."""
    look = '<w:pStyle w:val="Normal"/><w:bidi w:val="0"/><w:jc w:val="start"/><w:rPr></w:rPr>'
    words = "<w:r><w:rPr></w:rPr><w:t>{}</w:t></w:r>"
    return "".join(paragraph(words.format(line), properties=look) for line in ("Dear Ben,", "thank you.", "Ana"))


def _something_unknown() -> str:
    unknown = '<x:gadget xmlns:x="urn:example:unknown" x:size="3">{}</x:gadget>'
    block = unknown.format(paragraph("Words in a gadget"))
    formula = "<m:oMath><m:r><m:t>a+b</m:t></m:r></m:oMath>"
    return (
        paragraph("Before.") + block + paragraph("A formula: ", formula) + paragraph("x", unknown.format(run("y")), "z")
    )


def _wide_page_between() -> str:
    ends_section = paragraph(properties=f"<w:sectPr>{pages()}</w:sectPr>")
    ends_wide_one = paragraph(properties=f"<w:sectPr>{pages(16838, 11906)}</w:sectPr>")
    wide = table(tuple("abcdefgh"))
    return paragraph("Before the table.") + ends_section + wide + ends_wide_one + paragraph("After the table.")


NUMBER_AT_THE_RIGHT = root("ftr", paragraph(complex_field(" PAGE ", run("3")), properties='<w:jc w:val="right"/>'))
A_BORDER = '<w:pgBorders><w:top w:val="single" w:sz="4" w:space="24" w:color="auto"/></w:pgBorders>'

WORD_FILES: dict[str, WordFile] = {
    "letter": WordFile(paragraph("Dear Ben,") + paragraph("thank you for the bread.") + paragraph() + paragraph("Ana")),
    "letter-of-libreoffice": WordFile(_letter_of_libreoffice(), {"styles": STYLES_OF_LIBREOFFICE}),
    "report": WordFile(
        paragraph("One", note_reference("footnote", 1), ".")
        + paragraph("Two", note_reference("footnote", 2), ".")
        + paragraph("Three."),
        {"footnotes": notes("footnote", ["The first note.", "The second note."])},
    ),
    "forty-footnotes": WordFile(
        "".join(paragraph(f"Line {n}", note_reference("footnote", n)) for n in range(1, 41)),
        {"footnotes": notes("footnote", [f"Note {n}" for n in range(1, 41)])},
    ),
    "endnotes": WordFile(
        paragraph("One", note_reference("endnote", 1)), {"endnotes": notes("endnote", ["At the end."])}
    ),
    "comments-header-table": WordFile(
        paragraph("One", *(f'<w:r><w:commentReference w:id="{n}"/></w:r>' for n in range(3)))
        + table(("a", "b"))
        + paragraph(),
        {"comments": comments(["Really?", "Sure?", "Why?"]), "header1": root("hdr", paragraph("Draft"))},
    ),
    "comment-header-footer": WordFile(
        paragraph("The text", '<w:r><w:commentReference w:id="0"/></w:r>'),
        {
            "comments": comments(["Really?"]),
            "header1": root("hdr", paragraph("Draft")),
            "footer1": root("ftr", paragraph("Page 1")),
        },
    ),
    "look": WordFile(
        paragraph("Shopping", properties='<w:pStyle w:val="Heading1"/>')
        + paragraph("Buy ", run("today", "<w:b/>"), ":")
        + paragraph("Bread", properties=IN_LIST)
        + paragraph("Milk", properties=IN_LIST),
        {"styles": STYLES, "numbering": NUMBERING},
    ),
    "something-unknown": WordFile(_something_unknown()),
    "words-in-table": WordFile(paragraph("Before.") + table((NOON,)) + paragraph("After.")),
    "words-in-form-field": WordFile(
        paragraph(
            "When? ",
            complex_field(
                " FORMTEXT ", run(NOON), '<w:name w:val="When"/><w:enabled/><w:calcOnExit w:val="0"/><w:textInput/>'
            ),
        )
    ),
    "words-in-text-box": WordFile(_text_box_beside_words()),
    "words-in-footnote": WordFile(
        paragraph("See", note_reference("footnote", 1)), {"footnotes": notes("footnote", [NOON])}
    ),
    "table-of-bread": WordFile(table(("Bread", "2"), ("Milk", "1")) + paragraph()),
    "nested-table": WordFile(table(("Outer", table(("Inner",)) + paragraph("After inner"))) + paragraph()),
    "tracked-changes": WordFile(_tracked_changes()),
    "fields": WordFile(_fields()),
    "content-controls": WordFile(_content_controls()),
    "special-characters": WordFile(
        _special_characters(), links={"rIdLink": ("hyperlink", "https://example.invalid/bread")}
    ),
    "letter-paper": WordFile(paragraph("Dear Ana,"), pages=pages(12240, 15840, upright=1701, beside=1134)),
    "page-number-at-the-right": WordFile(paragraph("The text"), {"footer1": NUMBER_AT_THE_RIGHT}),
    "footer-with-words": WordFile(
        paragraph("The text"), {"footer1": root("ftr", paragraph("Draft, page ", complex_field(" PAGE ", run("3"))))}
    ),
    "wide-page-between": WordFile(_wide_page_between()),
    "margins-without-room": WordFile(paragraph("The text"), pages=pages(beside=5800)),
    "two-columns": WordFile(paragraph("The text"), pages=pages() + '<w:cols w:num="2" w:space="708"/>'),
    "page-border": WordFile(paragraph("The text"), pages=pages() + A_BORDER),
    "room-for-binding": WordFile(paragraph("The text"), pages=pages(gutter=567)),
    "macro": WordFile(
        paragraph("This file has a macro."),
        macros=b"stand-in",
        main_type="application/vnd.ms-word.document.macroEnabled.main+xml",
    ),
    "picture-from-the-internet": WordFile(
        paragraph("Look: ", linked_picture()), links={"rIdPicture": ("image", "https://example.invalid/picture.png")}
    ),
}


def strict(file: WordFile) -> bytes:
    """The file in the strict form of the format: the same names in other namespaces."""
    parts = []
    for part in file.package_parts():
        content = part.packed.decode()
        for transitional, other in STRICT.items():
            content = content.replace(transitional, other)
        parts.append(stored(part.name, content.encode()))
    return write(parts)


def with_large_text(unit: str, times: int) -> bytes:
    """A letter whose one part has `unit` very often between the start and the end of its body."""
    parts = WordFile("|").package_parts()
    before, after = parts[2].packed.split(b"|")
    parts[2] = repeated(parts[2].name, before, unit.encode(), times, after)
    return write(parts)
