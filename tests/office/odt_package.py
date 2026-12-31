"""OpenDocument files as packages: their parts, the manifest, and the ones that are encrypted, flat or very large."""

from dataclasses import dataclass, field

from odt_words import body_of, root, style
from package import Part, repeated, stored, write

DECLARATION = '<?xml version="1.0" encoding="UTF-8"?>\n'
OPENDOCUMENT = "application/vnd.oasis.opendocument"
TEXT = f"{OPENDOCUMENT}.text"
MANIFEST = "urn:oasis:names:tc:opendocument:xmlns:manifest:1.0"
LOEXT = "urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0"


STANDARD = style("Standard", "paragraph")
PAGE_LAYOUT = '<style:page-layout style:name="Page"><style:page-layout-properties fo:page-width="21cm"/>'
PAGE_LAYOUT += "</style:page-layout>"


def page_layout(says: str, inside: str = "", name: str = "Page") -> str:
    """How pages are."""
    properties = f"<style:page-layout-properties {says}>{inside}</style:page-layout-properties>"
    return f'<style:page-layout style:name="{name}">{properties}</style:page-layout>'



@dataclass
class OdfFile:
    """What a file has: its text, and what else stands beside it."""

    body: str
    automatic: str = ""
    before_body: str = ""
    named: str = STANDARD
    margins: str = ""
    layout: str = PAGE_LAYOUT
    more_pages: str = ""
    parts: dict[str, tuple[str, bytes]] = field(default_factory=dict)
    kind: str = TEXT
    body_kind: str = "text"

    def package_parts(self) -> list[Part]:
        inside = f"<office:body><office:{self.body_kind}>{self.body}</office:{self.body_kind}></office:body>"
        automatic = f"<office:automatic-styles>{self.automatic}</office:automatic-styles>"
        master = f'<style:master-page style:name="Standard" style:page-layout-name="Page">{self.margins}'
        styles = f"<office:styles>{self.named}</office:styles>"
        styles += f"<office:automatic-styles>{self.layout}</office:automatic-styles>"
        styles += f"<office:master-styles>{master}</style:master-page>{self.more_pages}</office:master-styles>"
        parts = {
            "content.xml": ("text/xml", xml(root("document-content", self.before_body + automatic + inside))),
            "styles.xml": ("text/xml", xml(root("document-styles", styles))),
            **self.parts,
        }
        entries = [("/", self.kind), *((name, kind) for name, (kind, _) in parts.items())]
        # The kind of an object is that of its folder, which is no part itself.
        return [
            stored("mimetype", self.kind.encode()),
            *(stored(name, content) for name, (_, content) in parts.items() if not name.endswith("/")),
            stored("META-INF/manifest.xml", manifest([entry(name, kind) for name, kind in entries])),
        ]


def xml(content: str) -> bytes:
    return (DECLARATION + content).encode()


def entry(name: str, kind: str, inside: str = "", size: str = "") -> str:
    return (
        f'<manifest:file-entry manifest:full-path="{name}" manifest:media-type="{kind}"{size}>{inside}'
        "</manifest:file-entry>"
    )


def manifest(entries: list[str]) -> bytes:
    declared = f'xmlns:manifest="{MANIFEST}" xmlns:loext="{LOEXT}" manifest:version="1.3"'
    return xml(f"<manifest:manifest {declared}>{''.join(entries)}</manifest:manifest>")


def flat(text: str) -> bytes:
    """The text as one XML file."""
    body = body_of(text)
    return xml(root("document", f"<office:styles>{STANDARD}</office:styles>{body}", f' office:mimetype="{TEXT}"'))


def _encryption(algorithm: str, derivation: str, more: str = "") -> str:
    return (
        "<manifest:encryption-data "
        f'manifest:checksum-type="{MANIFEST}#sha256-1k" '
        'manifest:checksum="c3RhbmQtaW4="><manifest:algorithm manifest:initialisation-vector="c3RhbmQtaW4=" '
        f'manifest:algorithm-name="{algorithm}"/><manifest:start-key-generation manifest:key-size="32" '
        'manifest:start-key-generation-name="http://www.w3.org/2000/09/xmldsig#sha256"/><manifest:key-derivation '
        f'manifest:key-derivation-name="{derivation}" manifest:key-size="32" manifest:salt="c3RhbmQtaW4="{more}/>'
        "</manifest:encryption-data>"
    )


def password() -> bytes:
    """As LibreOffice writes it since 2024: the whole file is one encrypted part."""
    cost = ' loext:argon2-iterations="3" loext:argon2-memory="65536" loext:argon2-lanes="4"'
    derivation = "urn:org:documentfoundation:names:experimental:office:manifest:argon2id"
    data = _encryption("http://www.w3.org/2009/xmlenc11#aes256-gcm", derivation, cost)
    entries = [entry("encrypted-package", TEXT, data, ' manifest:size="4096"')]
    return write(
        [
            stored("mimetype", TEXT.encode()),
            stored("encrypted-package", bytes(range(256)) * 16),
            stored("META-INF/manifest.xml", manifest(entries)),
        ]
    )


def password_of_each_part() -> bytes:
    """As every program wrote it before, and most still do: each part is encrypted by itself."""
    data = _encryption("http://www.w3.org/2001/04/xmlenc#aes256-cbc", "PBKDF2", ' manifest:iteration-count="100000"')
    names = ["content.xml", "styles.xml", "meta.xml"]
    entries = [entry(name, "text/xml", data, ' manifest:size="4096"') for name in names]
    return write(
        [
            stored("mimetype", TEXT.encode()),
            *(stored(name, bytes(range(256)) * 16) for name in names),
            stored("META-INF/manifest.xml", manifest([entry("/", TEXT), *entries])),
        ]
    )


def with_large_text(unit: str, times: int) -> bytes:
    """A letter whose text has `unit` very often between its start and its end."""
    parts = OdfFile("|").package_parts()
    before, after = parts[1].packed.split(b"|")
    parts[1] = repeated(parts[1].name, before, unit.encode(), times, after)
    return write(parts)
