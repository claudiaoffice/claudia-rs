// The name of a file made of a document, from the document's own: one that Windows, macOS and Linux accept. The rules are
// those the device has for the document's file (D3221, `file_names.rs`), so that both are called the same.

/** The file name of a document that has no name a file could have. */
const UNTITLED = 'Untitled'

/** How many bytes of the name are kept, at most: with an ending, and what a browser adds while it saves, it stays below the
 *  143 bytes that encrypted home folders on Linux allow. */
const LONGEST = 110

// eslint-disable-next-line no-control-regex -- the characters it looks for are those no file may have
const REFUSED = /[\u0000-\u001f\u007f-\u009f/\\:*?"<>|]/g
/** Windows drops dots and spaces at the end, and a dot in front hides the file. */
const AROUND = /^[.\s]+|[.\s]+$/g
/** The names Windows keeps for devices, whatever comes after a dot in them. */
const DEVICE = /^(?:con|prn|aux|nul|conin\$|conout\$|(?:com|lpt)[0-9¹²³])\s*(?:\.|$)/i

/** What the file of the document called `name` is called; `ending` is without its dot. */
export function fileNameOf(name: string, ending: string): string {
  const without = name.toLowerCase().endsWith(`.${ending}`) ? name.slice(0, -ending.length - 1) : name
  const stem = cut((without || name).replace(REFUSED, '-').replace(AROUND, '')).replace(AROUND, '') || UNTITLED
  return `${DEVICE.test(stem) ? '_' : ''}${stem}.${ending}`
}

/** The first bytes of `name`, no character cut in two. */
function cut(name: string): string {
  const bytes = new Uint8Array(LONGEST)
  const { written } = new TextEncoder().encodeInto(name, bytes)
  return new TextDecoder('utf-8', { ignoreBOM: true }).decode(bytes.subarray(0, written))
}
