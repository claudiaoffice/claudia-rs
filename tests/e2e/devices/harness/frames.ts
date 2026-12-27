// The peer protocol's frames as a relay between two devices reads them (D3160, D3165): the preamble, then each frame a `u32`
// length, big-endian, that counts the byte naming its kind and the message after it.

/** The bytes each end sends first (D3160, D3202): `claudia`, a zero byte, the major and the minor version, 32 random. */
const PREAMBLE_BYTES = 44
/** The bytes of a frame's length. */
const LENGTH_BYTES = 4
/** The byte that names a device hello (D3202). */
const DEVICE_HELLO = 11
/** The bytes of a device's id, which a device hello begins with. */
const DEVICE_ID_BYTES = 32

/** A whole piece of one way of a connection: the preamble, whose kind is `null`, or a frame with the byte of its kind. */
export interface Piece {
  bytes: Buffer
  kind: number | null
}

/** Reads the frames of one way of a connection from its bytes as they come: the preamble, then whole frames. */
export class Frames {
  private buffered = Buffer.alloc(0)
  private preambleRead = false

  /** Every whole piece the bytes so far complete: the preamble first, then each frame with its length. */
  push(bytes: Buffer): Piece[] {
    this.buffered = Buffer.concat([this.buffered, bytes])
    const pieces: Piece[] = []
    for (;;) {
      const length = this.preambleRead ? frameLength(this.buffered) : PREAMBLE_BYTES
      if (length === null || this.buffered.length < length) return pieces
      const whole = this.buffered.subarray(0, length)
      pieces.push({ bytes: whole, kind: this.preambleRead ? (whole[LENGTH_BYTES] ?? null) : null })
      this.buffered = this.buffered.subarray(length)
      this.preambleRead = true
    }
  }
}

/** The whole length of the frame `bytes` begin with, its length's bytes included; `null` until they came. */
function frameLength(bytes: Buffer): number | null {
  return bytes.length < LENGTH_BYTES ? null : LENGTH_BYTES + bytes.readUInt32BE(0)
}

/** `piece` as it leaves a router the dialling device is behind: its device hello says that it can't be reached, so that the
 *  other device never dials it past the relay. */
export function behindARouter(piece: Piece): Piece {
  if (piece.kind !== DEVICE_HELLO) return piece
  const nameAt = LENGTH_BYTES + 1 + DEVICE_ID_BYTES
  const [nameLength, nameLengthBytes] = varint(piece.bytes, nameAt)
  const body = Buffer.concat([piece.bytes.subarray(LENGTH_BYTES, nameAt + nameLengthBytes + nameLength), Buffer.from([0])])
  const length = Buffer.alloc(LENGTH_BYTES)
  length.writeUInt32BE(body.length)
  return { kind: piece.kind, bytes: Buffer.concat([length, body]) }
}

/** The number `postcard` wrote at `at`, 7 bits a byte, the lowest first, and how many bytes it takes. */
function varint(bytes: Buffer, at: number): [value: number, length: number] {
  let value = 0
  for (let index = 0; ; index++) {
    const byte = bytes[at + index]
    if (byte === undefined) throw new Error('the frame ended within a number')
    value += (byte & 0x7f) * 2 ** (7 * index)
    if (byte < 0x80) return [value, index + 1]
  }
}
