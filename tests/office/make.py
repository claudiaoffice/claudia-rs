"""Writes the files in `tests/office/docx` and `tests/office/odt`, the same bytes every time. See README.md.

python tests/office/make.py            writes them
python tests/office/make.py --check    says which are not as they would be written
"""

import base64
import struct
import sys
from pathlib import Path

from odt import odf_files
from package import write
from word import WORD_FILES, paragraph, strict, with_large_text

FOLDER = Path(__file__).parent
SECTOR = 512
END_OF_CHAIN, FREE, DIRECTORY = 0xFFFFFFFE, 0xFFFFFFFF, 0xFFFFFFFD

PICTURE = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=="
)


def compound_file(streams: dict[str, bytes]) -> bytes:
    """An OLE compound file with `streams`, each of at least 4096 bytes, as shorter ones are kept in another way."""
    sectors: list[bytes] = []
    chains: list[int] = []
    entries = [_entry("Root Entry", 5, child=1, start=END_OF_CHAIN, size=0)]
    for number, (name, content) in enumerate(streams.items(), 1):
        start, count = len(sectors), -(-len(content) // SECTOR)
        padded = content.ljust(count * SECTOR, b"\0")
        sectors += [padded[at : at + SECTOR] for at in range(0, len(padded), SECTOR)]
        chains += [*range(start + 1, start + count), END_OF_CHAIN]
        after = number + 1 if number < len(streams) else FREE
        entries.append(_entry(name, 2, right=after, start=start, size=len(content)))
    first_of_directory = len(sectors)
    sectors.append(b"".join(entries).ljust(SECTOR, b"\0"))
    chains += [END_OF_CHAIN, DIRECTORY]
    table = struct.pack("<128I", *chains, *[FREE] * (128 - len(chains)))
    header = b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1" + bytes(16) + struct.pack("<HHHHH", 0x3E, 3, 0xFFFE, 9, 6) + bytes(6)
    header += struct.pack("<IIIIIIIII", 0, 1, first_of_directory, 0, 4096, END_OF_CHAIN, 0, END_OF_CHAIN, 0)
    header += struct.pack("<109I", len(sectors), *[FREE] * 108)
    return header + b"".join(sectors) + table


def _entry(name: str, kind: int, *, right: int = FREE, child: int = FREE, start: int, size: int) -> bytes:
    written = name.encode("utf-16-le")
    entry = written.ljust(64, b"\0") + struct.pack("<HBBIII", len(written) + 2, kind, 1, FREE, right, child)
    return entry + bytes(36) + struct.pack("<IQ", start, size)


def word_files() -> dict[str, bytes]:
    made = {name: write(file.package_parts()) for name, file in WORD_FILES.items()}
    made["report-strict"] = strict(WORD_FILES["report"])
    made["password"] = compound_file({"EncryptedPackage": bytes(4096), "EncryptionInfo": bytes(4096)})
    # Cut off in the middle, as when a download stops.
    made["damaged"] = made["report"][: len(made["report"]) // 2]
    made["Holiday"] = PICTURE
    lines = "".join(paragraph(f"Line {number} of a book that is too long.") for number in range(1, 101))
    made["too-much-text"] = with_large_text(lines, 1500)
    made["unpacks-to-very-much"] = with_large_text(" ", 64 << 20)
    return {f"{name}.docx": content for name, content in made.items()}


def files() -> dict[str, bytes]:
    """All files by their paths from this folder on."""
    made = {f"docx/{name}": content for name, content in word_files().items()}
    made |= {f"odt/{name}": content for name, content in odf_files().items()}
    made["odt/Holiday.odt"] = PICTURE
    return made


def main() -> int:
    is_check = sys.argv[1:] == ["--check"]
    made = files()
    differs = [
        name
        for name, content in made.items()
        if not (FOLDER / name).exists() or (FOLDER / name).read_bytes() != content
    ]
    kept = [path for folder in ("docx", "odt") for path in (FOLDER / folder).glob("*")]
    differs += [name for path in kept if (name := path.relative_to(FOLDER).as_posix()) not in made]
    if is_check:
        print("\n".join(differs) or "all files are as they would be written")
        return 1 if differs else 0
    for name, content in made.items():
        (FOLDER / name).parent.mkdir(exist_ok=True)
        (FOLDER / name).write_bytes(content)
    return 0


if __name__ == "__main__":
    sys.exit(main())
