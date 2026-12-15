// The SVG mock-ups of claudiaoffice-log/notes/mockups as Penpot layers: every <rect>, <circle>, <line>, <path> and
// <text> of a mock becomes a rectangle, an ellipse, a path or a text of its own, in a board as large as the mock's
// viewBox, so that a mock can be changed in Penpot like any other design.
//
// The mocks are flat (no groups, no transforms; one line per <text>), which is what this reader handles; anything else
// throws, so a mock drawn another way is noticed rather than half read. Colours stay the mock's own (they are not
// tokens: a mock is a picture of an idea, not the product). Text is measured in the browser like every other text of
// the file, and placed by its baseline the way SVG places it.
import { readFileSync } from 'node:fs'
import { board, circle, path, rect, text } from './model.mjs'
import { vector } from './library.mjs'
import { parsePath } from './svgpath.mjs'

/** The families the mocks name, and the font Penpot draws each with (its Google font id). Families Penpot does not
 *  have are drawn in the font with the same widths where there is one (Liberation → Arimo, Tinos), else in a near one. */
export const MOCK_FONTS = {
  Inter: { family: 'Inter', fontId: 'gfont-inter' },
  Fraunces: { family: 'Fraunces', fontId: 'gfont-fraunces' },
  'JetBrains Mono': { family: 'JetBrains Mono', fontId: 'gfont-jetbrains-mono' },
  Arimo: { family: 'Arimo', fontId: 'gfont-arimo' },
  Caladea: { family: 'Caladea', fontId: 'gfont-caladea' },
  Carlito: { family: 'Carlito', fontId: 'gfont-carlito' },
  'Liberation Sans': { family: 'Arimo', fontId: 'gfont-arimo' },
  'Liberation Serif': { family: 'Tinos', fontId: 'gfont-tinos' },
  Tinos: { family: 'Tinos', fontId: 'gfont-tinos' },
  'DejaVu Sans': { family: 'Noto Sans', fontId: 'gfont-noto-sans' },
  'DejaVu Serif': { family: 'Noto Serif', fontId: 'gfont-noto-serif' },
  'DejaVu Sans Mono': { family: 'JetBrains Mono', fontId: 'gfont-jetbrains-mono' },
}

const ENTITIES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" }
const decode = (s) =>
  s.replace(/&(#x[0-9a-f]+|#\d+|\w+);/gi, (m, e) => (e[0] === '#' ? String.fromCodePoint(e[1] === 'x' || e[1] === 'X' ? parseInt(e.slice(2), 16) : +e.slice(1)) : ENTITIES[e] ?? m))

const attrsOf = (tag) => Object.fromEntries([...tag.matchAll(/([\w:-]+)="([^"]*)"/g)].map((m) => [m[1], decode(m[2])]))

/** '#rgb', '#rrggbb' or '#rrggbbaa' (or 'none') -> { raw, opacity } | null */
function paint(v, opacity = 1) {
  if (!v || v === 'none' || v === 'transparent') return null
  let m = v.match(/^#([0-9a-f]{3})$/i)
  if (m) v = `#${[...m[1]].map((c) => c + c).join('')}`
  m = v.match(/^#([0-9a-f]{6})([0-9a-f]{2})?$/i)
  if (m) return { raw: `#${m[1].toUpperCase()}`, opacity: Math.round((m[2] ? parseInt(m[2], 16) / 255 : 1) * opacity * 1000) / 1000 }
  if (v === 'white') return { raw: '#FFFFFF', opacity }
  if (v === 'black') return { raw: '#000000', opacity }
  throw new Error(`svg-import: cannot read the colour "${v}"`)
}

function strokeOf(a) {
  const c = paint(a.stroke, a['stroke-opacity'] === undefined ? 1 : +a['stroke-opacity'])
  if (!c) return undefined
  const s = { raw: c.raw, opacity: c.opacity, width: +(a['stroke-width'] ?? 1), align: 'center' }
  if (a['stroke-dasharray'] && a['stroke-dasharray'] !== 'none') {
    const [dash, gap] = a['stroke-dasharray'].split(/[\s,]+/).map(Number)
    Object.assign(s, { style: 'dashed', dash, dashGap: gap ?? dash })
  }
  if (a['stroke-linecap'] === 'round') s.cap = 'round'
  return s
}

/** The arrow heads of the mock (<marker>), drawn where a line or a path ends, turned the way it goes. */
function markersOf(svg) {
  const out = {}
  for (const m of svg.matchAll(/<marker\b([^>]*)>([\s\S]*?)<\/marker>/g)) {
    const a = attrsOf(m[1])
    const p = attrsOf(m[2].match(/<path\b[^>]*>/)[0])
    const [, , vw] = (a.viewBox ?? '0 0 10 10').split(/\s+/).map(Number)
    out[a.id] = { d: p.d, fill: p.fill, refX: +(a.refX ?? 0), refY: +(a.refY ?? 0), scale: +(a.markerWidth ?? 3) / vw, userSpace: a.markerUnits === 'userSpaceOnUse' }
  }
  return out
}

function arrowHead(marker, [x, y], angle, strokeWidth, name) {
  const k = marker.scale * (marker.userSpace ? 1 : strokeWidth)
  const cos = Math.cos(angle)
  const sin = Math.sin(angle)
  const at = (px, py) => {
    const dx = (px - marker.refX) * k
    const dy = (py - marker.refY) * k
    return [x + dx * cos - dy * sin, y + dx * sin + dy * cos]
  }
  const segs = parsePath(marker.d).map((s) => (s[0] === 'Z' ? s : [s[0], ...s.slice(1).reduce((acc, v, i, arr) => (i % 2 ? acc : [...acc, ...at(v, arr[i + 1])]), [])]))
  return vector(name, segs, 1, { fill: paint(marker.fill ?? '#000000') ?? undefined })
}

/** Where the last segment of a path ends, and the angle it arrives at. */
function ending(segs) {
  let start = [0, 0]
  let end = [0, 0]
  let from = [0, 0]
  for (const s of segs) {
    if (s[0] === 'M') {
      start = [s[1], s[2]]
      end = start
      continue
    }
    if (s[0] === 'Z') {
      from = end
      end = start
    } else if (s[0] === 'L') {
      from = end
      end = [s[1], s[2]]
    } else {
      from = [s[3], s[4]]
      end = [s[5], s[6]]
      if (from[0] === end[0] && from[1] === end[1]) from = [s[1], s[2]]
    }
  }
  return { end, angle: Math.atan2(end[1] - from[1], end[0] - from[0]) }
}

const short = (t, n = 40) => (t.length > n ? `${t.slice(0, n - 1)}…` : t)

/** One mock as a board of layers. `measurer` places the texts; `name` is the board's name. */
export async function svgBoard(file, name, measurer) {
  const svg = readFileSync(file, 'utf8')
  const root = attrsOf(svg.match(/<svg\b[^>]*>/)[0])
  const [vx, vy, vw, vh] = (root.viewBox ?? `0 0 ${root.width} ${root.height}`).split(/[\s,]+/).map(Number)
  const rootFamily = root['font-family']
  const markers = markersOf(svg)
  const body = svg.replace(/<defs>[\s\S]*?<\/defs>/g, '').replace(/<(title|desc)\b[^>]*>[\s\S]*?<\/\1>/g, '')
  const kids = []
  const at = (x, y) => [x - vx, y - vy]
  let n = 0
  for (const m of body.matchAll(/<(rect|circle|ellipse|line|path|text|g|use|image|polyline|polygon|tspan)\b([^>]*?)(\/>|>([\s\S]*?)<\/\1>)/g)) {
    const [, tag, rawAttrs, , inner] = m
    const a = attrsOf(rawAttrs)
    if (a.transform) throw new Error(`svg-import: ${file}: transforms are not read (${tag})`)
    const fill = paint(a.fill ?? (tag === 'line' ? 'none' : '#000000'), a['fill-opacity'] === undefined ? +(a.opacity ?? 1) : +a['fill-opacity'])
    const stroke = strokeOf(a)
    n++
    if (tag === 'rect') {
      const [x, y] = at(+(a.x ?? 0), +(a.y ?? 0))
      kids.push(rect(`rect ${n}`, { x, y, w: +a.width, h: +a.height, radius: +(a.rx ?? a.ry ?? 0), fill: fill ?? undefined, stroke }))
    } else if (tag === 'circle' || tag === 'ellipse') {
      const rx = +(a.r ?? a.rx)
      const ry = +(a.r ?? a.ry)
      const [cx, cy] = at(+a.cx, +a.cy)
      kids.push(circle(`circle ${n}`, { x: cx - rx, y: cy - ry, w: 2 * rx, h: 2 * ry, fill: fill ?? undefined, stroke }))
    } else if (tag === 'line' || tag === 'path') {
      const segs = tag === 'line' ? [['M', ...at(+a.x1, +a.y1)], ['L', ...at(+a.x2, +a.y2)]] : parsePath(a.d).map((s) => (s[0] === 'Z' ? s : [s[0], ...s.slice(1).map((v, i) => v - (i % 2 ? vy : vx))]))
      const v = vector(`${tag} ${n}`, segs, 1, { fill: tag === 'line' ? undefined : fill ?? undefined, stroke })
      v.w = Math.max(v.w, 0.01)
      v.h = Math.max(v.h, 0.01)
      kids.push(v)
      const mk = a['marker-end']?.match(/url\(#([^)]+)\)/)?.[1]
      if (mk) {
        if (!markers[mk]) throw new Error(`svg-import: ${file}: no marker ${mk}`)
        const { end, angle } = ending(segs)
        kids.push(arrowHead(markers[mk], end, angle, stroke?.width ?? 1, `arrow ${n}`))
      }
    } else if (tag === 'text') {
      if (/<tspan/.test(inner ?? '')) throw new Error(`svg-import: ${file}: <tspan> is not read`)
      const content = decode((inner ?? '').replace(/\s+/g, ' ').trim())
      if (!content) continue
      const families = (a['font-family'] ?? rootFamily ?? 'Inter').split(',').map((f) => f.trim().replace(/^['"]|['"]$/g, ''))
      const known = families.find((f) => MOCK_FONTS[f])
      if (!known) throw new Error(`svg-import: ${file}: no Penpot font for ${families.join(', ')}`)
      const f = MOCK_FONTS[known]
      const weight = a['font-weight'] === 'bold' ? 700 : +(a['font-weight'] ?? 400)
      const font = { family: f.family, fontId: f.fontId, size: +(a['font-size'] ?? 16), weight, style: a['font-style'] === 'italic' ? 'italic' : 'normal', lh: 'normal', ls: 0, transform: 'none' }
      const width = (await measurer.text(font, content)).width
      const { ascent, descent } = await measurer.metrics(font)
      const lh = await measurer.lineHeight(font)
      const anchor = a['text-anchor'] ?? 'start'
      const [x0, y0] = at(+(a.x ?? 0) + +(a.dx ?? 0), +(a.y ?? 0) + +(a.dy ?? 0))
      const x = anchor === 'end' ? x0 - width : anchor === 'middle' ? x0 - width / 2 : x0
      const y = y0 - ascent - (lh - ascent - descent) / 2
      kids.push(text(short(content), content, { font, x, y, color: fill ?? { raw: '#000000' } }))
    } else throw new Error(`svg-import: ${file}: <${tag}> is not read`)
  }
  return board(name, { w: vw, h: vh, clip: true, fill: { raw: '#FFFFFF' } }, ...kids)
}
