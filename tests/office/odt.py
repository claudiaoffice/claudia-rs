"""The small OpenDocument files of `tests/office/odt`: what each has in it. Written by `make.py`."""

from odt_package import (
    OPENDOCUMENT,
    STANDARD,
    TEXT,
    OdfFile,
    flat,
    page_layout,
    password,
    password_of_each_part,
    with_large_text,
    xml,
)
from odt_words import (
    NOON,
    PICTURE_HREF,
    annotation,
    changed,
    changes,
    element,
    form_mark,
    frame,
    h,
    index,
    linked_object,
    note,
    p,
    root,
    span,
    style,
    table,
)
from package import write


def _letter_of_libreoffice() -> OdfFile:
    """Plain paragraphs with everything LibreOffice puts around them, which says nothing."""
    declared = "".join(
        f'<text:sequence-decl text:display-outline-level="0" text:name="{name}"/>' for name in ("Illustration", "Table")
    )
    own = style(
        "P1",
        "paragraph",
        '<style:paragraph-properties fo:text-align="left" style:justify-single-word="false" '
        'style:writing-mode="lr-tb"/>'
        '<style:text-properties officeooo:rsid="000395dd" officeooo:paragraph-rsid="000395dd"/>',
        parent="Standard",
    )
    language = '<style:text-properties fo:language="en" fo:country="GB" officeooo:rsid="0004a1b2"/>'
    standard = style(
        "Standard",
        "paragraph",
        '<style:paragraph-properties fo:text-align="left" style:justify-single-word="false" fo:orphans="0"/>'
        '<style:text-properties fo:font-size="12pt"/>',
    )
    default = (
        '<style:default-style style:family="paragraph"><style:paragraph-properties style:writing-mode="page"/>'
        '<style:text-properties fo:font-size="12pt" fo:language="en" fo:country="US"/></style:default-style>'
    )
    settings = '<office:settings><config:config-item-set config:name="ooo:view-settings"/></office:settings>'
    meta = "<office:meta><meta:generator>LibreOffice/26.2</meta:generator></office:meta>"
    rdf = '<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/>'
    return OdfFile(
        f"<text:sequence-decls>{declared}</text:sequence-decls>"
        + p("Dear Ben,", "P1")
        + p("", "P1")
        + p(f"thank <text:s/>you {span('for the bread', 'T1')}.", "P1")
        + p("Ana", "P1"),
        automatic=own + style("T1", "text", language),
        before_body="<office:scripts/><office:font-face-decls/>",
        named=default + standard,
        parts={
            "settings.xml": ("text/xml", xml(root("document-settings", settings))),
            "meta.xml": ("text/xml", xml(root("document-meta", meta))),
            "manifest.rdf": ("application/rdf+xml", xml(rdf)),
            "Thumbnails/thumbnail.png": ("image/png", b"stand-in"),
            "Basic/script-lc.xml": (
                "text/xml",
                xml('<library:libraries xmlns:library="http://openoffice.org/2000/library"/>'),
            ),
        },
    )


def _tracked_changes() -> OdfFile:
    """As `tracked-changes.docx`, and a deletion that was marked as a range, as LibreOffice reads too."""
    region = [
        changed("ct1", "deletion", p("old")),
        changed("ct2", "insertion"),
        changed("ct3", "deletion", p("") + p("")),
        changed("ct4", "deletion", p("moved")),
        changed("ct5", "insertion"),
        changed("ct6", "format-change"),
        changed("ct7", "deletion", p("old row")),
        changed("ct8", "insertion"),
        changed("ct9", "deletion"),
    ]
    start, end = '<text:change-start text:change-id="{}"/>', '<text:change-end text:change-id="{}"/>'
    bold = style("T1", "text", '<style:text-properties fo:font-weight="bold"/>')
    return OdfFile(
        changes(*region)
        + p(f'Say <text:change text:change-id="ct1"/>{start.format("ct2")}new{end.format("ct2")} words.')
        + p('First half,<text:change text:change-id="ct3"/> second half.')
        + p('<text:change text:change-id="ct4"/>stays')
        + p(f"{start.format('ct5')}moved{end.format('ct5')}")
        + p(f"{start.format('ct6')}{span('now bold', 'T1')}{end.format('ct6')}")
        + table((p('<text:change text:change-id="ct7"/>'),), (p(f"{start.format('ct8')}new row{end.format('ct8')}"),))
        + p(f"Kept{start.format('ct9')} dropped")
        + p("dropped too")
        + p(f"and dropped{end.format('ct9')}, all of it.")
        + p("End."),
        automatic=bold,
    )


def _fields() -> str:
    parts = [
        p("Page <text:page-number>7</text:page-number> of <text:page-count>9</text:page-count>"),
        p(
            'Today is <text:date text:date-value="2026-12-01">1 December</text:date>, '
            "<text:author-name>Ben</text:author-name>."
        ),
        p(
            'It is <text:conditional-text text:condition="ooow:1" text:string-value-if-true="so" '
            'text:string-value-if-false="hidden in the code">so</text:conditional-text>.'
        ),
        index("table-of-content", "Contents", p("First chapter<text:tab/>1") + p("Second chapter<text:tab/>2")),
        p(
            "Colour: "
            + form_mark("FORMDROPDOWN", {"Dropdown_ListEntry": ("red", "green"), "Dropdown_Selected": ("1",)})
        ),
        p('An entry<text:alphabetical-index-mark text:string-value="Entry"/> for the index.'),
        p(
            'Figure <text:sequence text:name="Figure" text:formula="ooow:Figure+1">1</text:sequence>, '
            '<text:user-defined text:name="Client">Bakery</text:user-defined>'
        ),
        # Of a field that LibreOffice does not know, the words before the separator are its code.
        p(
            'Cited <field:fieldmark-start text:name="Z" field:type="vnd.oasis.opendocument.field.UNHANDLED"/>ADDIN code'
            "<field:fieldmark-separator/>(Knuth)<field:fieldmark-end/>."
        ),
    ]
    return "".join(parts)


def _form_fields() -> OdfFile:
    text = '<form:text form:name="Name" form:id="control1" form:current-value="Typed in"/>'
    box = '<form:checkbox form:name="Agree" form:id="control2" form:label="I agree" form:current-state="checked"/>'
    forms = f'<office:forms><form:form form:name="Form">{text}{box}</form:form></office:forms>'
    control = '<draw:control text:anchor-type="as-char" svg:width="3cm" svg:height="1cm" draw:control="{}"/>'
    return OdfFile(
        forms
        + p(
            'When? <field:fieldmark-start text:name="When" field:type="vnd.oasis.opendocument.field.FORMTEXT"/>'
            f"<field:fieldmark-separator/>{NOON}<field:fieldmark-end/>"
        )
        # Older programs write no separator: all of it is the result.
        + p(
            'Old: <field:fieldmark-start text:name="Old" field:type="vnd.oasis.opendocument.field.FORMTEXT"/>as before'
            "<field:fieldmark-end/>"
        )
        + p(f"Done {form_mark('FORMCHECKBOX', {'Checkbox_Checked': ('true',)})}")
        + p('Name: <text:text-input text:description="Your name">Ben</text:text-input>')
        + p(
            '<text:drop-down text:name="Size"><text:label text:value="S"/>'
            '<text:label text:value="M"/>M</text:drop-down>'
        )
        + p('<text:placeholder text:placeholder-type="text">&lt;Your town&gt;</text:placeholder>')
        + p(control.format("control1") + control.format("control2"))
    )


def _content_controls() -> str:
    control = "<loext:content-control {}>{}</loext:content-control>"
    return (
        p("Around " + control.format('loext:alias="Title"', "a run") + ".")
        + p(control.format('loext:showing-place-holder="true"', "Click here to enter text."))
        + p(control.format('loext:checkbox="true" loext:checked="true"', "☒") + " done")
    )


def _special_characters() -> OdfFile:
    signs = '<style:text-properties style:font-name="Wingdings"/>'
    return OdfFile(
        p("no\u2011break, soft\u00adhyphen,<text:tab/>tab,<text:line-break/>line, \U0001f35e")
        + p("  not kept <text:s/>kept  ")
        + p('<text:s text:c="3"/>three, a\n\t  line')
        + p(f"one{span(' ', 'T1')} blank{span('  only ', 'T1')} here")
        + p('Next<text:soft-page-break/> page <text:bookmark text:name="here"/>mark')
        + p(span("\uf04a", "T1"))
        + p("\n   laid\n   out\n  "),
        automatic=style("T1", "text", signs),
    )


def _drawings() -> OdfFile:
    size = 'svg:width="3cm" svg:height="1cm"'
    title = "<svg:title>A name</svg:title><svg:desc>What it shows</svg:desc>"
    group = f"<draw:rect {size}>{title}{p('In a group')}</draw:rect>"
    group += f'<draw:line svg:x2="1cm" svg:y2="1cm">{p("")}</draw:line>'
    picture = f'<draw:image xlink:href="{PICTURE_HREF}">{p("")}</draw:image>'
    second_form = '<draw:image xlink:href="Pictures/small.png"/>'
    return OdfFile(
        p(f"A picture: {frame(picture + second_form + title)}")
        + p(f"A group: <draw:g>{group}</draw:g>")
        + p(
            f"Letters: <draw:custom-shape {size}>{p('Big and curved')}"
            '<draw:enhanced-geometry draw:type="fontwork"/></draw:custom-shape>'
        )
        + p(f'A link: <draw:a xlink:href="https://example.invalid/">{frame(picture)}</draw:a>')
        + p(f"Nothing in it: <draw:ellipse {size}/>"),
        parts={PICTURE_HREF: ("image/png", b"stand-in"), "Pictures/small.png": ("image/png", b"stand-in")},
    )


def _objects() -> OdfFile:
    math = "http://www.w3.org/1998/Math/MathML"
    half = "<mfrac><mrow><mi>a</mi><mo>+</mo><mi>b</mi></mrow><mn>2</mn></mfrac>"
    source = '<annotation encoding="StarMath 5.0">{a+b} over 2</annotation>'
    formula = f'<math xmlns="{math}"><semantics><mrow>{half}</mrow>{source}</semantics></math>'
    chart = root("document-content", "<office:body><office:chart><chart:chart/></office:chart></office:body>")
    cells = table((p("Not to be read"),))
    sheet = root("document-content", f"<office:body><office:spreadsheet>{cells}</office:spreadsheet></office:body>")
    return OdfFile(
        p(f"A formula: {linked_object('Object 1')}")
        + p(f"A chart: {linked_object('Object 2')}")
        + p(f"A table of another program: {linked_object('Object 3')}")
        + p(f"Something old: {frame(element('draw:object-ole', './Object 4'))}"),
        parts={
            "Object 1/content.xml": ("text/xml", xml(formula)),
            "Object 1/": (f"{OPENDOCUMENT}.formula", b""),
            "Object 2/content.xml": ("text/xml", xml(chart)),
            "Object 2/": (f"{OPENDOCUMENT}.chart", b""),
            "Object 3/content.xml": ("text/xml", xml(sheet)),
            "Object 3/": (f"{OPENDOCUMENT}.spreadsheet", b""),
            "Object 4": ("application/vnd.sun.star.oleobject", b"stand-in"),
            **{f"ObjectReplacements/Object {n}": ("image/png", b"stand-in") for n in (1, 2, 3)},
        },
    )


def _hidden() -> OdfFile:
    hides = '<style:text-properties text:display="none"/>'
    shows = '<style:text-properties text:display="true"/>'
    section = '<text:section text:name="S{}" {}>{}</text:section>'
    return OdfFile(
        p(f"Seen {span('not seen ' + span('but this', 'T2'), 'T1')}")
        + p("All hidden", "P1")
        + p("Hidden by its named style", "P2")
        + section.format(1, 'text:display="none"', p("In a hidden section"))
        + section.format(
            2, 'text:display="condition" text:condition="ooow:1" text:is-hidden="true"', p("Hidden for now")
        )
        + section.format(3, 'text:display="condition" text:condition="ooow:0"', p("Shown for now"))
        + p('<text:hidden-text text:condition="ooow:1" text:string-value="told nobody" text:is-hidden="true"/>Field')
        + p('<text:hidden-paragraph text:condition="ooow:1" text:is-hidden="true"/>Hidden by a field'),
        automatic=style("T1", "text", hides)
        + style("T2", "text", shows)
        + style("P1", "paragraph", hides, "Standard")
        + style("P2", "paragraph", parent="Secret"),
        named=STANDARD + style("Secret", "paragraph", hides, "Standard"),
    )


def _look() -> OdfFile:
    bold = '<style:text-properties fo:font-weight="bold"/>'
    lists = '<text:list-style style:name="L1"><text:list-level-style-bullet text:level="1" text:bullet-char="-"/>'
    items = "".join(f"<text:list-item>{p(words)}</text:list-item>" for words in ("Bread", "Milk"))
    return OdfFile(
        h("Shopping", "Heading_20_1")
        + p(f"Buy {span('today', 'T1')}:")
        + f'<text:list text:style-name="L1">{items}</text:list>',
        automatic=style("T1", "text", bold) + lists + "</text:list-style>",
        named=STANDARD + style("Heading_20_1", "paragraph", bold, "Standard"),
    )


def _pages() -> OdfFile:
    breaks = '<style:paragraph-properties fo:break-before="page"/>'
    columns = '<style:section-properties><style:columns fo:column-count="2"/></style:section-properties>'
    return OdfFile(
        p("First page.")
        + p("Second page.", "P1")
        + f'<text:section text:name="Two" text:style-name="Sect1">{p("In two columns.")}</text:section>',
        automatic=style("P1", "paragraph", breaks, "Standard") + style("Sect1", "section", columns),
    )


def _sections_and_lists() -> str:
    inner = f"<text:list><text:list-item>{p('Deeper')}</text:list-item></text:list>"
    header = f"<text:list-header>{p('Above the list')}</text:list-header>"
    items = f"<text:list-item>{p('Outer')}{inner}</text:list-item>"
    numbered = f"<text:number>1.</text:number>{p('Numbered')}"
    numbered = f'<text:numbered-paragraph text:level="1">{numbered}</text:numbered-paragraph>'
    inside = f'<text:section text:name="Inner">{p("In two sections")}</text:section>'
    around = f'<text:section text:name="Outer">{inside}</text:section>'
    return p("Before.") + around + f"<text:list>{header}{items}</text:list>" + numbered + p("After.")


def _something_unknown() -> str:
    unknown = '<x:gadget xmlns:x="urn:example:unknown" x:size="3">{}</x:gadget>'
    return (
        p("Before.")
        + unknown.format(p("Words in a gadget"))
        + p(f"x{unknown.format('y')}z")
        + unknown.format("Loose words")
    )


def _ruby() -> str:
    ruby = "<text:ruby><text:ruby-base>漢字</text:ruby-base><text:ruby-text>kanji</text:ruby-text></text:ruby>"
    return p(f"Read {ruby} aloud.")


def _versions() -> OdfFile:
    earlier = [write(OdfFile(p(words)).package_parts()) for words in ("The first draft.", "The second draft.")]
    listed = "".join(
        f'<VL:version-entry VL:title="Version{n}" VL:comment="" VL:creator="Ben" dc:date-time="2026-12-0{n}T09:00:00"/>'
        for n in (1, 2)
    )
    declared = 'xmlns:VL="http://openoffice.org/2001/versions-list" xmlns:dc="http://purl.org/dc/elements/1.1/"'
    return OdfFile(
        p("As Ben last saved it."),
        parts={
            "VersionList.xml": ("", xml(f"<VL:version-list {declared}>{listed}</VL:version-list>")),
            **{f"Versions/Version{n}": ("", content) for n, content in enumerate(earlier, 1)},
        },
    )


def _macro() -> OdfFile:
    library = 'xmlns:library="http://openoffice.org/2000/library" library:name="Standard"'
    module = (
        '<script:module xmlns:script="http://openoffice.org/2000/script" script:name="Module1">stand-in</script:module>'
    )
    named = f'<library:library {library}><library:element library:name="Module1"/></library:library>'
    return OdfFile(
        p("This file has a macro."),
        parts={
            "Basic/script-lc.xml": ("text/xml", xml(f"<library:libraries {library}/>")),
            "Basic/Standard/script-lb.xml": ("text/xml", xml(named)),
            "Basic/Standard/Module1.xml": ("text/xml", xml(module)),
        },
    )


def _signed() -> OdfFile:
    signature = (
        '<Signature xmlns="http://www.w3.org/2000/09/xmldsig#"><SignatureValue>stand-in</SignatureValue></Signature>'
    )
    namespace = "urn:oasis:names:tc:opendocument:xmlns:digitalsignature:1.0"
    signatures = f'<document-signatures xmlns="{namespace}">{signature}</document-signatures>'
    return OdfFile(p("Signed."), parts={"META-INF/documentsignatures.xml": ("text/xml", xml(signatures))})


def _margins() -> OdfFile:
    """Words were taken out of the header with tracked changes, and the left pages have a header of their own."""
    gone = changes(changed("ct1", "deletion", p("Secret ")))
    changed_words = p('<text:change text:change-id="ct1"/>Draft')
    header = f"<style:header>{gone}{changed_words}</style:header>"
    left = f'<style:header-left style:display="false">{p("Left")}</style:header-left>'
    footer = f"<style:footer>{p('Page <text:page-number>1</text:page-number>')}</style:footer>"
    return OdfFile(p("The text"), margins=header + left + footer)


def _paper(width: str, height: str, upright: str = "2.54cm", beside: str = "2.54cm") -> str:
    margins = f'fo:margin-top="{upright}" fo:margin-bottom="{upright}" '
    margins += f'fo:margin-left="{beside}" fo:margin-right="{beside}"'
    return f'fo:page-width="{width}" fo:page-height="{height}" {margins}'


def _on_pages(says: str, inside: str = "") -> OdfFile:
    return OdfFile(p("The text"), layout=page_layout(says, inside))


def _wide_page_between() -> OdfFile:
    begins = [
        f'<style:style style:name="{name}" style:family="paragraph" style:parent-style-name="Standard" '
        f'style:master-page-name="{page}"/>'
        for name, page in (("P1", "Wide"), ("P2", "Standard"))
    ]
    wide = page_layout(_paper("29.7cm", "21cm") + ' style:print-orientation="landscape"', name="WidePage")
    return OdfFile(
        p("Before the table.") + p("", "P1") + table(tuple(p(cell) for cell in "abcdefgh")) + p("After the table.", "P2"),
        automatic="".join(begins),
        layout=page_layout(_paper("21cm", "29.7cm")) + wide,
        more_pages='<style:master-page style:name="Wide" style:page-layout-name="WidePage"/>',
    )


def _footer(words: str) -> OdfFile:
    right = style("Right", "paragraph", '<style:paragraph-properties fo:text-align="end"/>', "Standard")
    return OdfFile(
        p("The text"),
        named=STANDARD + right,
        margins=f"<style:footer>{p(words, 'Right')}</style:footer>",
    )


ODF_FILES: dict[str, OdfFile] = {
    "letter.odt": OdfFile(p("Dear Ben,") + p("thank you for the bread.") + p("") + p("Ana")),
    "letter-of-libreoffice.odt": _letter_of_libreoffice(),
    "report.odt": OdfFile(
        p(f"One{note('The first note.')}.") + p(f"Two{note('The second note.', 2)}.") + p("Three."),
    ),
    "endnotes.odt": OdfFile(p(f"One{note('At the end.', kind='endnote')}")),
    "comments-header-table.odt": OdfFile(
        p("One" + "".join(annotation(words) for words in ("Really?", "Sure?", "Why?")))
        + table((p("a"), p("b")))
        + p(""),
        margins=f"<style:header>{p('Draft')}</style:header>",
    ),
    "comment-header-footer.odt": OdfFile(
        p(f'The {annotation("Really?", "c1")}text<office:annotation-end office:name="c1"/>'),
        margins=f"<style:header>{p('Draft')}</style:header><style:footer>{p('Page 1')}</style:footer>",
    ),
    "header-with-changes.odt": _margins(),
    "look.odt": _look(),
    "pages.odt": _pages(),
    "hidden.odt": _hidden(),
    "ruby.odt": OdfFile(_ruby()),
    "something-unknown.odt": OdfFile(_something_unknown()),
    "sections-and-lists.odt": OdfFile(_sections_and_lists()),
    "words-in-text-box.odt": OdfFile(
        p(
            f"Before the box.{frame(f'<draw:text-box>{p(NOON)}</draw:text-box>')}"
            f'<draw:custom-shape svg:width="5cm" svg:height="2cm">{p("In a shape")}</draw:custom-shape>After the box.'
        )
    ),
    "table-of-bread.odt": OdfFile(table((p("Bread"), p("2")), (p("Milk"), p("1"))) + p("")),
    "nested-table.odt": OdfFile(table((p("Outer"), table((p("Inner"),)) + p("After inner"))) + p("")),
    "tracked-changes.odt": _tracked_changes(),
    "two-earlier-versions.odt": _versions(),
    "fields.odt": OdfFile(_fields()),
    "form-fields.odt": _form_fields(),
    "content-controls.odt": OdfFile(_content_controls()),
    "special-characters.odt": _special_characters(),
    "text-box.odt": OdfFile(p(f"Before.{frame(f'<draw:text-box>{p(NOON)}</draw:text-box>')}After.")),
    "page-number.odt": OdfFile(p("Page <text:page-number>1</text:page-number>")),
    "tracked-changes-in-words.odt": OdfFile(
        changes(changed("ct1", "deletion", p("old")), changed("ct2", "insertion"))
        + p(
            'Say <text:change text:change-id="ct1"/><text:change-start text:change-id="ct2"/>new'
            '<text:change-end text:change-id="ct2"/> words.'
        )
    ),
    "link.odt": OdfFile(
        p('To <text:a xlink:type="simple" xlink:href="https://example.invalid/bread">a link</text:a>.')
    ),
    "drawings.odt": _drawings(),
    "objects.odt": _objects(),
    "letter-paper.odt": OdfFile(p("Dear Ana,"), layout=page_layout(_paper("8.5in", "11in", "3cm", "2cm"))),
    "page-number-at-the-right.odt": _footer("<text:page-number>3</text:page-number>"),
    "footer-with-words.odt": _footer("Draft, page <text:page-number>3</text:page-number>"),
    "wide-page-between.odt": _wide_page_between(),
    "margins-without-room.odt": _on_pages(_paper("21cm", "29.7cm", beside="10.2cm")),
    "two-columns.odt": _on_pages(_paper("21cm", "29.7cm"), '<style:columns fo:column-count="2"/>'),
    "page-border.odt": _on_pages(_paper("21cm", "29.7cm") + ' fo:border="0.5pt solid #000000"'),
    # LibreOffice counts the extra room into the margin on the left.
    "room-for-binding.odt": _on_pages(
        _paper("21cm", "29.7cm").replace('margin-left="2.54cm"', 'margin-left="3.54cm"') + ' loext:margin-gutter="1cm"'
    ),
    "macro.odt": _macro(),
    "signed.odt": _signed(),
    "picture-from-the-internet.odt": OdfFile(
        p(f"Look: {frame(element('draw:image', 'https://example.invalid/picture.png'))}")
    ),
    "Letterhead.ott": OdfFile(p("Dear"), kind=f"{TEXT}-template"),
    "table.ods": OdfFile(table((p("Bread"), p("2"))), kind=f"{OPENDOCUMENT}.spreadsheet", body_kind="spreadsheet"),
    "presentation.odp": OdfFile(
        '<draw:page draw:name="One" draw:master-page-name="Standard">'
        + frame(f"<draw:text-box>{p(NOON)}</draw:text-box>")
        + "</draw:page>",
        kind=f"{OPENDOCUMENT}.presentation",
        body_kind="presentation",
    ),
}


def odf_files() -> dict[str, bytes]:
    made = {name: write(file.package_parts()) for name, file in ODF_FILES.items()}
    made["flat-letter.fodt"] = flat(ODF_FILES["letter.odt"].body)
    made["password.odt"] = password()
    made["password-of-each-part.odt"] = password_of_each_part()
    # Cut off in the middle, as when a download stops.
    made["damaged.odt"] = made["report.odt"][: len(made["report.odt"]) // 2]
    lines = "".join(p(f"Line {number} of a book that is too long.") for number in range(1, 101))
    made["too-much-text.odt"] = with_large_text(lines, 1500)
    made["unpacks-to-very-much.odt"] = with_large_text(" ", 64 << 20)
    return made
