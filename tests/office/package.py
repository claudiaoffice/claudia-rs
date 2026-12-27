"""Writes office packages with the same bytes every time, on every system and with every Python.

Parts are stored, not packed, since another zlib packs differently. The two files that have to be small and unpack to
much are packed here, by hand.
"""

import struct
import zlib
from dataclasses import dataclass

FIRST_OF_JANUARY_1980 = 0x21
STORED, DEFLATED = 0, 8


@dataclass(frozen=True)
class Part:
    """A part as it lies in the zip."""

    name: str
    packed: bytes
    method: int
    size: int
    checksum: int


def stored(name: str, content: bytes) -> Part:
    return Part(name, content, STORED, len(content), zlib.crc32(content))


def repeated(name: str, before: bytes, unit: bytes, times: int, after: bytes) -> Part:
    """A part with `unit` very often: written once, then copied by references to what came before it."""
    content = before + unit * times + after
    references = len(unit) * (times - 1) // 258
    # A reference copies 258 bytes, so the last few of the last unit are written out.
    copied_to = len(before + unit) + references * 258
    packed = _stored_blocks(before + unit) + _references(len(unit), references)
    packed += _stored_blocks(content[copied_to:], last=True)
    if zlib.decompress(packed, -15) != content:
        raise AssertionError(name)
    return Part(name, packed, DEFLATED, len(content), zlib.crc32(content))


def write(parts: list[Part]) -> bytes:
    """The zip with `parts`, in their order."""
    files, directory = b"", b""
    for part in parts:
        name = part.name.encode()
        sizes = struct.pack("<III", part.checksum, len(part.packed), part.size)
        common = struct.pack("<HHHHH", 20, 0x800, part.method, 0, FIRST_OF_JANUARY_1980) + sizes
        common += struct.pack("<HH", len(name), 0)
        directory += (
            b"PK\x01\x02" + struct.pack("<H", 20) + common + struct.pack("<HHHII", 0, 0, 0, 0, len(files)) + name
        )
        files += b"PK\x03\x04" + common + name + part.packed
    end = struct.pack("<HHHHIIH", 0, 0, len(parts), len(parts), len(directory), len(files), 0)
    return files + directory + b"PK\x05\x06" + end


def _stored_blocks(content: bytes, last: bool = False) -> bytes:
    chunks = [content[start : start + 65535] for start in range(0, len(content), 65535)] or [b""]
    blocks = b""
    for number, chunk in enumerate(chunks, 1):
        is_final = last and number == len(chunks)
        blocks += struct.pack("<BHH", is_final, len(chunk), len(chunk) ^ 0xFFFF) + chunk
    return blocks


class _Bits:
    """Bits from the lowest of each byte on, as deflate wants them."""

    def __init__(self) -> None:
        self.value = 0
        self.count = 0

    def add(self, value: int, count: int) -> None:
        self.value |= value << self.count
        self.count += count


def _references(distance: int, times: int) -> bytes:
    """A block that copies 258 bytes from `distance` before, `times` times, and an empty stored one to end on a byte."""
    base, code, extra_bits = 1, 0, 0
    while base + (1 << extra_bits) <= distance:
        base += 1 << extra_bits
        code += 1
        extra_bits = max(0, code // 2 - 1)
    bits = _Bits()
    bits.add(0b100, 3)  # not the last block, with codes of its own
    bits.add(29, 5)  # 286 codes for lengths,
    bits.add(code, 5)  # as many for distances as are needed,
    bits.add(14, 4)  # and 18 for the lengths of these codes: 1 is the eighteenth in their fixed order.
    order = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1]
    for symbol in order:
        bits.add({18: 2, 0: 2, 1: 1}.get(symbol, 0), 3)
    one, none, many = (0b0, 1), (0b01, 2), (0b11, 2)
    # Only the codes 256 (the end) and 285 (258 bytes) and the one distance are used, each with one bit.
    zeros = [(138, True), (118, True), (0, False), (28, True), (0, False)]
    for count, is_run in zeros:
        if is_run:
            bits.add(*many)
            bits.add(count - 11, 7)
        else:
            bits.add(*one)
    for _ in range(code):
        bits.add(*none)
    bits.add(*one)
    extra = distance - base
    for start in range(0, times, 4096):
        chunk = _Bits()
        for _ in range(min(4096, times - start)):
            chunk.add(0b01 | extra << 2, 2 + extra_bits)
        bits.add(chunk.value, chunk.count)
    bits.add(0, 1)
    bits.add(0b000, 3)
    bits.count = (bits.count + 7) // 8 * 8
    bits.add(0xFFFF0000, 32)
    return bits.value.to_bytes(bits.count // 8, "little")
