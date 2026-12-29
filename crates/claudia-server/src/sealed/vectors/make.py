"""Makes `vectors.json`: one of each sealed object of E18.9, worked out apart from claudia's own code, from the decisions alone.

Needs the package `cryptography`. Run it only when a decision changes the bytes: `python3 make.py > vectors.json`.
Everything random is fixed here but the signatures, which `cryptography` makes with random numbers of its own.
"""

import hashlib
import hmac
import json
import struct

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec, utils
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

ORDER = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFC7634D81F4372DDF581A0DB248B0A77AECEC196ACCC52973


def sha(*parts):
    return hashlib.sha256(b"".join(parts)).digest()


def hkdf(secret, info, hash_name="sha256", length=32):
    size = hashlib.new(hash_name).digest_size
    key = hmac.new(bytes(size), secret, hash_name).digest()
    return expand(key, info, hash_name, length)


def expand(key, info, hash_name, length):
    made, last, number = b"", b"", 1
    while len(made) < length:
        last = hmac.new(key, last + info + bytes([number]), hash_name).digest()
        made, number = made + last, number + 1
    return made[:length]


nonces = iter(range(1, 10_000))


def seal(key, clear, content):
    nonce = next(nonces).to_bytes(12, "big")
    return nonce + AESGCM(key).encrypt(nonce, content, clear)


def object_key(part, label, of):
    return hkdf(part, b"claudia 1 sealing " + label + b"\0" + of)


class Pair:
    """A key pair on P-384 whose private half is a small number."""

    def __init__(self, number):
        self.number = number
        self.private = ec.derive_private_key(number, ec.SECP384R1())
        form = (serialization.Encoding.X962, serialization.PublicFormat.UncompressedPoint)
        self.public = self.private.public_key().public_bytes(*form)

    def sign(self, kind, said):
        made = self.private.sign(b"claudia 1 " + kind + b"\0" + said, ec.ECDSA(hashes.SHA384()))
        r, s = utils.decode_dss_signature(made)
        return r.to_bytes(48, "big") + min(s, ORDER - s).to_bytes(48, "big")


def hpke(pair, public, info, clear, content):
    """RFC 9180, base mode: DHKEM(P-384, HKDF-SHA384), HKDF-SHA384, AES-256-GCM. `pair` is the one that would be drawn."""
    kem, suite = b"KEM" + struct.pack(">H", 0x11), b"HPKE" + struct.pack(">HHH", 0x11, 2, 2)

    def extract(suite, salt, label, secret):
        return hmac.new(salt or bytes(48), b"HPKE-v1" + suite + label + secret, "sha384").digest()

    def derive(suite, key, label, about, length):
        return expand(key, struct.pack(">H", length) + b"HPKE-v1" + suite + label + about, "sha384", length)

    point = ec.EllipticCurvePublicKey.from_encoded_point(ec.SECP384R1(), public)
    agreed = pair.private.exchange(ec.ECDH(), point)
    shared = derive(kem, extract(kem, b"", b"eae_prk", agreed), b"shared_secret", pair.public + public, 48)
    about = b"\0" + extract(suite, b"", b"psk_id_hash", b"") + extract(suite, b"", b"info_hash", info)
    secret = extract(suite, shared, b"secret", b"")
    key, nonce = derive(suite, secret, b"key", about, 32), derive(suite, secret, b"base_nonce", about, 12)
    return pair.public + AESGCM(key).encrypt(nonce, content, clear)


# postcard: numbers as varints, lists and strings with their length before them.
def number(value):
    made = b""
    while value >= 0x80:
        made, value = made + bytes([value & 0x7F | 0x80]), value >> 7
    return made + bytes([value])


def some(made):
    return b"\x01" + made


def several(items):
    return number(len(items)) + b"".join(items)


def words(text):
    return number(len(text.encode())) + text.encode()


NONE = b"\0"

# --- The document, its epoch and who is in it -------------------------------------------------------------------------
KEYS = [bytes([part]) * 32 for part in (1, 2, 3, 4)]
PEOPLE, _, STEPS, _ = KEYS
OLDER = [bytes([part]) * 32 for part in (5, 6, 7, 8)]
PARTS = (b"people\0", b"view\0", b"steps\0", b"chat\0")
ANA, BEN, OPENING, LAPTOP = Pair(0xA11A), Pair(0xBE11), Pair(0x09E6), Pair(0x1A97)
SECRET = bytes([9]) * 32
MARKS = bytes([12]) * 32
ACCESS = bytes([10]) * 32


def key_hashes(keys):
    return [sha(b"claudia 1 epoch key of ", part, key) for part, key in zip(PARTS, keys)]


def fingerprint(keys):
    return sha(b"claudia 1 keys of an epoch\0", *key_hashes(keys))


def dot(opening, counter):
    return number(opening) + number(counter)


DOCUMENT = struct.pack(">Q", 1) + bytes(8) + struct.pack(">Q", 1)
OPENING_ID = sha(OPENING.public)[:16]
KERNEL_OPENING = int.from_bytes(OPENING_ID[:8], "big")
EPOCH = bytes([0xE0]) * 32
PLACE = DOCUMENT + OPENING_ID


# --- Who opened the replica ------------------------------------------------------------------------------------------
def opening_record():
    clear = b"\x01" + DOCUMENT + EPOCH + OPENING.public
    said = number(0xBE) + sha(BEN.public) + bytes([4]) * 32 + several([EPOCH])
    said += BEN.sign(b"opening user", clear + said)
    made = clear + seal(object_key(STEPS, b"opening record", OPENING_ID), clear, said)
    return made + OPENING.sign(b"opening record", made)


# --- A step and a claim ----------------------------------------------------------------------------------------------
def entry(kind, counter, dots, epoch, previous, pieces):
    clear = b"\x01" + struct.pack(">QI", counter, dots) + (some(epoch) if epoch else NONE)
    clear += b"".join(struct.pack(">I", len(content) + 28) for _, content in pieces) + previous
    sealed = [seal(object_key(STEPS, label, OPENING_ID), PLACE + clear, content) for label, content in pieces]
    signature = OPENING.sign(kind, PLACE + clear + b"".join(sha(piece) for piece in sealed))
    return clear + b"".join(sealed) + signature


def hash_of_entry(made, pieces):
    """What the next entry names: the clear part, the hash of each piece, the signature."""
    start = 13 + (33 if made[13] else 1)
    sizes = [struct.unpack_from(">I", made, start + 4 * at)[0] for at in range(pieces)]
    clear = start + 4 * pieces + 32
    parts, at = [made[:clear]], clear
    for size in sizes:
        parts.append(sha(made[at : at + size]))
        at += size
    return sha(*parts, made[at:])


def step(previous):
    first = dot(1, 1)
    past = several([first]) + first + NONE + number(2) + number(1001) + some(several([EPOCH]))
    typed = number(0) + words("body") + NONE + NONE + words("Hello Ana")
    pieces = [(b"step past", past), (b"step command", bytes(range(16)) + several([typed]))]
    return entry(b"step", 1, 9, None, previous, pieces)


def claim(previous):
    held = number(KERNEL_OPENING) + number(1) + number(5)
    said = several([dot(KERNEL_OPENING, 1)]) + number(3) + number(1002) + number(0) + several([held]) + NONE
    return entry(b"lock entry", 1, 1, EPOCH, previous, [(b"lock entry", said)])


# --- Where Ben is, and what he types ---------------------------------------------------------------------------------
def shared(label, beside, body):
    clear = PLACE + beside + b"\x01" + EPOCH
    sealed = seal(object_key(STEPS, label, OPENING_ID), clear, body)
    return b"\x01" + EPOCH + sealed + OPENING.sign(label, clear + sealed)


# --- A people record -------------------------------------------------------------------------------------------------
def people_record(signed, epochs):
    name, key = sha(signed), bytes([11]) * 32
    made = b"\x01" + name + struct.pack(">H", len(epochs)) + b"".join(epochs)
    for epoch in epochs or [b""]:
        made += seal(object_key(PEOPLE, b"people record", name), DOCUMENT + name + epoch, key)
    content = ANA.sign(b"people record sealed", DOCUMENT + made) + struct.pack(">I", len(signed)) + signed
    return made + seal(key, DOCUMENT + made, content + bytes(-len(content) % 256))


# --- The line with the epoch's keys ----------------------------------------------------------------------------------
def epoch_keys():
    bound = fingerprint(KEYS)
    held = b"\x01" + b"".join(KEYS)
    own_point = Pair(0x77).public
    own = own_point + seal(object_key(SECRET, b"own epoch entry", own_point), bound, held)
    own = bytes([13]) * 8 + own
    mark = hkdf(MARKS, b"claudia 1 mark of an epoch entry\0" + BEN.public)[:8]
    bens = mark + hpke(Pair(0x88), BEN.public, b"claudia 1 epoch entry", bound, held + bytes(12))
    unused = [bytes([14 + at]) * 8 + Pair(0x90 + at).public + bytes([at]) * 157 for at in range(6)]
    entries = sorted([own, bens, *unused])
    older = b"".join(seal(object_key(new, b"older epoch", fingerprint(OLDER)), b"", old) for new, old in zip(KEYS, OLDER))
    access = seal(object_key(PEOPLE, b"access key", bound), b"", ACCESS)
    device = hpke(Pair(0x99), LAPTOP.public, b"claudia 1 access key for a device", bound, ACCESS)
    made = b"\x01" + b"".join(key_hashes(KEYS)) + struct.pack(">H", len(entries)) + b"".join(entries)
    made += struct.pack(">H", 1) + b"".join(key_hashes(OLDER)) + older
    return made + b"\x01" + access + struct.pack(">H", 1) + device


RECORD = opening_record()
STEP = step(sha(RECORD))
made = {
    "opening record": RECORD,
    "step": STEP,
    "hash of the step": hash_of_entry(STEP, 2),
    "claim": claim(sha(RECORD)),
    "presence": shared(b"presence", struct.pack(">Q", 7), b"where Ben is"),
    "preview": shared(b"preview", struct.pack(">QQ", 1, 8), b"what Ben types"),
    "people record": people_record(b"Ben accepts", [EPOCH]),
    "founding record": people_record(b"Ana founded it", []),
    "epoch keys": epoch_keys(),
    "access key hash": sha(b"claudia 1 hash of an access key\0", ACCESS),
    "unfinished typing": seal(object_key(SECRET, b"unfinished typing", b""), b"", b"secret plan"),
}
print(json.dumps({name: value.hex() for name, value in made.items()}, indent=2))
