// The browser's side of document-fonts.ts (E3.13 slice h, D1046): a face is a FontFace in `document.fonts`, so CSS
// `font-family` in every editor draws with it; a swap keeps the line at the top of a scrolled editor where it was.
import { descriptors, type Face, type FaceHost } from './document-fonts'

/** The line at the top of each scrolled editor and where it is, to put it back after the text was laid out again. */
function readingPlace(): () => void {
  const places = [...document.querySelectorAll<HTMLElement>('[data-region="document"]')]
    .filter((scroller) => scroller.scrollTop > 0)
    .flatMap((scroller) => {
      const box = scroller.getBoundingClientRect()
      const line = document.elementFromPoint(box.left + box.width / 2, box.top + 1)
      return line && scroller.contains(line) ? [{ scroller, line, top: line.getBoundingClientRect().top }] : []
    })
  return () => {
    for (const { scroller, line, top } of places) scroller.scrollTop += line.getBoundingClientRect().top - top
  }
}

/** The page's faces; `null` where there is no FontFace API (outside a browser), and the editors draw as before. */
export function browserFaces(): FaceHost<FontFace> | null {
  if (typeof FontFace === 'undefined' || typeof document === 'undefined') return null
  return {
    load: (face: Face) => new FontFace(face.family, face.file.bytes.slice().buffer as ArrayBuffer, descriptors(face.file)).load(),
    swap(add, remove) {
      const putBack = readingPlace()
      for (const face of remove) document.fonts.delete(face)
      for (const face of add) document.fonts.add(face)
      putBack()
    },
  }
}
