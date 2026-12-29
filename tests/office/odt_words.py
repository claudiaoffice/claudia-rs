"""The words of OpenDocument that the files of `odt.py` are made of: paragraphs, notes, tables, changes, frames."""

_OASIS = "urn:oasis:names:tc:opendocument:xmlns"
_LIBREOFFICE = "urn:org:documentfoundation:names:experimental"
NAMESPACES = {
    "office": f"{_OASIS}:office:1.0",
    "text": f"{_OASIS}:text:1.0",
    "table": f"{_OASIS}:table:1.0",
    "style": f"{_OASIS}:style:1.0",
    "draw": f"{_OASIS}:drawing:1.0",
    "fo": f"{_OASIS}:xsl-fo-compatible:1.0",
    "svg": f"{_OASIS}:svg-compatible:1.0",
    "chart": f"{_OASIS}:chart:1.0",
    "form": f"{_OASIS}:form:1.0",
    "config": f"{_OASIS}:config:1.0",
    "meta": f"{_OASIS}:meta:1.0",
    "xlink": "http://www.w3.org/1999/xlink",
    "dc": "http://purl.org/dc/elements/1.1/",
    "loext": f"{_LIBREOFFICE}:office:xmlns:loext:1.0",
    "officeooo": "http://openoffice.org/2009/office",
    "field": "urn:openoffice:names:experimental:ooo-ms-interop:xmlns:field:1.0",
}
NOON = "Meet me at noon"
BEN = "<dc:creator>Ben</dc:creator><dc:date>2026-12-01T09:00:00</dc:date>"
PICTURE_HREF = "Pictures/bread.png"


def root(name: str, content: str, more: str = "") -> str:
    declared = " ".join(f'xmlns:{prefix}="{uri}"' for prefix, uri in NAMESPACES.items())
    return f'<office:{name} {declared} office:version="1.3"{more}>{content}</office:{name}>'


def body_of(content: str) -> str:
    return f"<office:body><office:text>{content}</office:text></office:body>"


def p(content: str, look: str = "Standard") -> str:
    return f'<text:p text:style-name="{look}">{content}</text:p>'


def h(content: str, look: str) -> str:
    return f'<text:h text:style-name="{look}" text:outline-level="1">{content}</text:h>'


def span(content: str, look: str) -> str:
    return f'<text:span text:style-name="{look}">{content}</text:span>'


def style(name: str, family: str, inside: str = "", parent: str = "") -> str:
    based_on = f' style:parent-style-name="{parent}"' if parent else ""
    return f'<style:style style:name="{name}" style:family="{family}"{based_on}>{inside}</style:style>'


def note(words: str, number: int = 1, kind: str = "footnote") -> str:
    return (
        f'<text:note text:id="ftn{number}" text:note-class="{kind}"><text:note-citation>{number}</text:note-citation>'
        f"<text:note-body>{p(words)}</text:note-body></text:note>"
    )


def annotation(words: str, name: str = "") -> str:
    named = f' office:name="{name}"' if name else ""
    return (
        f"<office:annotation{named}>{BEN}<meta:creator-initials>B</meta:creator-initials>{p(words)}</office:annotation>"
    )


def table(*rows: tuple[str, ...]) -> str:
    """A table whose cells have the content given."""
    inside = f'<table:table-column table:number-columns-repeated="{len(rows[0])}"/>'
    for row in rows:
        cells = "".join(f'<table:table-cell office:value-type="string">{cell}</table:table-cell>' for cell in row)
        inside += f"<table:table-row>{cells}</table:table-row>"
    return f'<table:table table:name="Table1">{inside}</table:table>'


def changes(*regions: str) -> str:
    return f"<text:tracked-changes>{''.join(regions)}</text:tracked-changes>"


def changed(name: str, kind: str, taken_out: str = "") -> str:
    """A tracked change, with the words that it took out."""
    info = f"<office:change-info>{BEN}</office:change-info>"
    return (
        f'<text:changed-region xml:id="{name}" text:id="{name}"><text:{kind}>{info}{taken_out}</text:{kind}>'
        "</text:changed-region>"
    )


def index(kind: str, title: str, content: str) -> str:
    template = f"<text:index-title-template>{title}</text:index-title-template>"
    heading = f'<text:index-title text:name="Head">{p(title)}</text:index-title>'
    return (
        f'<text:{kind} text:name="{title}"><text:{kind}-source text:outline-level="3">{template}</text:{kind}-source>'
        f"<text:index-body>{heading}{content}</text:index-body></text:{kind}>"
    )


def form_mark(kind: str, parameters: dict[str, tuple[str, ...]]) -> str:
    """A field of a form that has no words of its own."""
    inside = "".join(
        f'<field:param field:name="{name}" field:value="{value}"/>'
        for name, values in parameters.items()
        for value in values
    )
    named = f'text:name="{kind}" field:type="vnd.oasis.opendocument.field.{kind}"'
    return f"<field:fieldmark {named}>{inside}</field:fieldmark>"


def frame(content: str) -> str:
    return f'<draw:frame text:anchor-type="as-char" svg:width="5cm" svg:height="2cm">{content}</draw:frame>'


def element(name: str, href: str) -> str:
    return f'<{name} xlink:href="{href}" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/>'


def linked_object(name: str) -> str:
    """An object in the file, and the picture of it that stands in for it."""
    return frame(element("draw:object", f"./{name}") + element("draw:image", f"./ObjectReplacements/{name}"))
