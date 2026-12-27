// Mocks drawn as HTML (doc/notes/mockups/*/mocks.mjs) as Penpot layers: a page is laid out by the browser, and every
// box, text and drawing on it becomes a board, a text or a path of its own at the place it has there.
//
// Colours, radii and text styles that are tokens become tokens again, so the layers follow a theme. Buttons, app icons,
// line icons and the wordmark become instances of the library's components: a drawing names its component in
// `data-app` or `data-glyph`, a button is a `.btn`. What the importer does not know, it throws on.
import { board, circle, instance, num, parseColorText, pick, rect, text } from './model.mjs'
import { appIconBoard, line, vector } from './library.mjs'
import { circlePath, parsePath } from './svgpath.mjs'
import { TYPE, fontSpecOf } from './tokens.mjs'

/** Runs in the page: the elements under <body> as data, with places relative to the page. */
function readPage() {
  const BOX = ['backgroundColor', 'backgroundImage', 'borderRadius', 'boxShadow', 'overflow', 'display', 'opacity']
  const rectOf = (r) => ({ x: r.left + scrollX, y: r.top + scrollY, w: r.width, h: r.height })
  const blockOf = (el) => (getComputedStyle(el).display === 'inline' ? blockOf(el.parentElement) : el)
  const breaks = (n) => !n || n.nodeName === 'BR' || (n.nodeType === 1 && !getComputedStyle(n).display.startsWith('inline'))
  const beside = (n, way) => {
    let s = n[way]
    while (s && s.nodeType === 3 && !s.data.trim()) s = s[way]
    return s
  }

  const readText = (node) => {
    const parent = node.parentElement
    const cs = getComputedStyle(parent)
    const range = document.createRange()
    const lines = []
    for (let i = 0; i < node.data.length; i++) {
      range.setStart(node, i)
      range.setEnd(node, i + 1)
      const r = range.getBoundingClientRect()
      if (!r.width) continue
      let l = lines.at(-1)
      const space = /\s/.test(node.data[i])
      if (space && (!l || r.top > l.top + l.h / 2)) continue // a line starts at its first letter
      if (!l || r.top > l.top + l.h / 2) lines.push((l = { text: '', left: r.left, top: r.top, h: r.height }))
      l.text += node.data[i]
      if (!space) l.right = r.right
    }
    const block = blockOf(parent)
    const b = getComputedStyle(block)
    const inFlex = /flex|grid/.test(cs.display)
    const size = parseFloat(cs.fontSize)
    return {
      kind: 'text',
      // a paragraph of its own stays one text; a run between others is cut into its lines
      whole: inFlex || (parent === block && breaks(beside(node, 'previousSibling')) && breaks(beside(node, 'nextSibling'))),
      width: block.clientWidth - parseFloat(b.paddingLeft) - parseFloat(b.paddingRight),
      // where a centred paragraph starts: its first line stands further in
      centred: cs.textAlign === 'center' ? block.getBoundingClientRect().left + scrollX + block.clientLeft + parseFloat(b.paddingLeft) : null,
      lines: lines.map((l) => ({ text: l.text.replace(/\s+/g, ' '), x: l.left + scrollX, y: l.top + scrollY, w: l.right - l.left, h: l.h })),
      font: {
        family: cs.fontFamily.split(',')[0].replace(/["']/g, ''),
        size,
        weight: +cs.fontWeight,
        style: cs.fontStyle,
        transform: cs.textTransform,
        ls: cs.letterSpacing === 'normal' ? 0 : parseFloat(cs.letterSpacing),
        lh: cs.lineHeight === 'normal' ? 'normal' : parseFloat(cs.lineHeight) / size,
      },
      color: cs.color,
      underline: !!parent.closest('.link'),
    }
  }

  const readSvg = (el) => {
    const r = rectOf(el.getBoundingClientRect())
    const vb = el.viewBox.baseVal
    const paths = (el.dataset.app || el.dataset.glyph ? [] : [...el.children]).map((c) => {
      const cs = getComputedStyle(c)
      const a = (n) => +c.getAttribute(n)
      if (c.nodeName !== 'path' && c.nodeName !== 'circle') throw new Error(`html-import: <${c.nodeName}> is not read`)
      return { d: c.getAttribute('d'), circle: c.nodeName === 'circle' ? [a('cx'), a('cy'), a('r')] : null, fill: cs.fill, stroke: cs.stroke, width: parseFloat(cs.strokeWidth) }
    })
    return { kind: 'svg', ...r, scale: r.w / vb.width, app: el.dataset.app, glyph: el.dataset.glyph, paths }
  }

  const read = (el) => {
    if (el.nodeName === 'svg') return readSvg(el)
    const cs = getComputedStyle(el)
    const n = { kind: 'box', tag: el.nodeName, cls: [...el.classList], ...rectOf(el.getBoundingClientRect()), css: Object.fromEntries(BOX.map((k) => [k, cs[k]])) }
    n.borders = ['Top', 'Right', 'Bottom', 'Left'].map((s) => ({ w: parseFloat(cs[`border${s}Width`]), style: cs[`border${s}Style`], color: cs[`border${s}Color`] }))
    n.outline = cs.outlineStyle === 'solid' ? { w: parseFloat(cs.outlineWidth), gap: parseFloat(cs.outlineOffset), color: cs.outlineColor } : null
    n.label = el.textContent.replace(/\s+/g, ' ').trim()
    n.children = [...el.childNodes].flatMap((c) => (c.nodeType === 1 && c.nodeName !== 'BR' ? [read(c)] : c.nodeType === 3 && c.data.trim() ? [readText(c)] : []))
    return n
  }
  return read(document.body)
}

/** The layer an element with a class (or tag) is, by name; others without a look of their own only pass their children on. */
const LAYERS = {
  modal: 'Window', bar: 'Title bar', field: 'Field', input: 'Input', sel: 'Select', box: 'Note', code: 'One-time code', opt: 'Place to send to', srv: 'Place', dash: 'Dashed button',
  doc: 'Document row', page: 'Front page', card: 'Card', side: 'Places', main: 'Documents', form: 'Open form', list: 'Document list', tools: 'Search and open', win: 'Document window', top: 'Top bar',
  paper: 'Page', toast: 'Notice', radio: 'Radio', d: 'Dot', st: 'State', buttons: 'Buttons', loss: 'Loss', entry: 'Import in the history', file: 'File', sec: 'Section', roster: 'People', act: 'Edit',
}

const SURFACES = ['surface', 'mist', 'paper', 'app-soft', 'ink', 'teal', 'rose', 'iris', 'faint']
const LINES = ['line-field', 'line', 'ink', 'iris', 'rose-dark', 'app', 'faint']
const WORDS = ['text', 'muted', 'app-text', 'rose-dark', 'paper']

export async function readMock(page) {
  return page.evaluate(readPage)
}

/** What readMock read, as one board of layers. */
export function mockBoard(name, root, { tokens, lib }) {
  const rgba = (css) => {
    let m = css.match(/^rgba?\(([\d.]+), ([\d.]+), ([\d.]+)(?:, ([\d.]+))?\)$/)
    if (m) return [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]]
    m = css.match(/^color\(srgb ([\d.e-]+) ([\d.e-]+) ([\d.e-]+)(?: \/ ([\d.e-]+))?\)$/)
    if (m) return [m[1] * 255, m[2] * 255, m[3] * 255, m[4] === undefined ? 1 : +m[4]]
    throw new Error(`html-import: cannot read the colour "${css}"`)
  }
  const tokenRgba = (t) => {
    const { hex, opacity } = parseColorText(tokens.value(`color.${t}`))
    return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)).concat(opacity)
  }
  /** The token with this colour among those of its role, or the colour itself; null: nothing to see. */
  const paint = (css, role) => {
    const c = rgba(css)
    if (c[3] === 0) return null
    const t = role.find((r) => tokenRgba(r).every((v, i) => Math.abs(v - c[i]) < (i === 3 ? 0.01 : 1.5)))
    if (t) return { token: `color.${t}` }
    return { raw: `#${c.slice(0, 3).map((v) => Math.round(v).toString(16).padStart(2, '0')).join('').toUpperCase()}`, opacity: Math.round(c[3] * 1000) / 1000 }
  }
  const fillOf = (p) => (p ? (p.token ?? p) : undefined)
  const strokeOf = (css, width, extra = {}) => {
    const p = paint(css, LINES)
    return p ? { ...(p.token ? { color: p.token } : p), width: width === 1 ? 'border.1' : width === 2 ? 'border.2' : width, ...extra } : undefined
  }
  const RADII = { 7: 'input-small', 8: 'field', 9: 'control', 10: 'row', 18: 'card' }
  const radiusOf = (r) => (RADII[r] ? `radius.${RADII[r]}` : r)

  const same = (a, b) => (a === 'normal' || b === 'normal' ? a === b : Math.abs(a - b) < 0.012)
  const styleOf = (f) => Object.keys(TYPE).find((k) => {
    const s = fontSpecOf(k)
    return s.family === f.family && s.size === f.size && s.weight === f.weight && (s.style ?? 'normal') === f.style && (s.transform ?? 'none') === f.transform && same(s.ls ?? 0, f.ls) && same(s.lh, f.lh)
  })
  const FONT_ID = { Inter: 'gfont-inter', Fraunces: 'gfont-fraunces', 'JetBrains Mono': 'gfont-jetbrains-mono', Sacramento: 'gfont-sacramento' }

  function texts(n, ox, oy) {
    const style = styleOf(n.font)
    if (!FONT_ID[n.font.family]) throw new Error(`html-import: no Penpot font for ${n.font.family}`)
    const look = { ...(style ? { style } : { font: { ...n.font, fontId: FONT_ID[n.font.family] } }), color: fillOf(paint(n.color, WORDS)), underline: n.underline }
    const make = (content, l, w) => {
      const lh = n.font.lh === 'normal' ? l.h : n.font.lh * n.font.size
      const words = content.trim()
      return text(words.length > 40 ? `${words.slice(0, 39)}…` : words, words, { ...look, x: l.x - ox, y: l.y - (lh - l.h) / 2 - oy, w })
    }
    const content = n.lines.map((l) => l.text.trim()).join(' ')
    if (n.whole && n.lines.length > 1 && n.centred !== null) return [Object.assign(make(content, { ...n.lines[0], x: n.centred }, n.width), { align: 'center' })]
    if (n.whole) return [make(content, n.lines[0], n.lines.length > 1 ? n.width : 'auto')]
    return n.lines.filter((l) => l.text.trim()).map((l) => make(l.text, l, 'auto'))
  }

  function svg(n, ox, oy) {
    const at = { x: n.x - ox, y: n.y - oy }
    if (n.app) {
      if (n.w === 22) return instance(pick(lib.appIcon, { App: n.app, Size: '22' }), at)
      return Object.assign(appIconBoard(n.app, n.w), at)
    }
    if (n.glyph) return instance(pick(lib.glyph, { Glyph: n.glyph }), at)
    return board('Icon', { w: n.w, h: n.h, ...at }, ...n.paths.map((p, i) => {
      const segs = p.circle ? circlePath(...p.circle) : parsePath(p.d)
      const fill = p.fill === 'none' ? undefined : fillOf(paint(p.fill, WORDS))
      const s = p.stroke === 'none' ? null : paint(p.stroke, WORDS)
      return vector(`path ${i + 1}`, segs, n.scale, { fill, stroke: s ? (s.token ? line(s.token, p.width * n.scale) : line(null, p.width * n.scale, s)) : undefined })
    }))
  }

  function gradientOf(css) {
    const m = css.match(/^linear-gradient\(([\d.]+)deg, (.+?\)) ([\d.]+)%, (.+\))\)$/)
    if (!m) throw new Error(`html-import: cannot read the background "${css}"`)
    const [, deg, from, at, to] = m
    const stop = (c, offset) => {
      const p = paint(c, SURFACES)
      const { hex, opacity } = p.token ? parseColorText(tokens.value(p.token)) : { hex: p.raw, opacity: p.opacity }
      return { color: hex, opacity, offset }
    }
    return {
      lazy: ({ w, h }) => {
        const a = (deg * Math.PI) / 180
        const [dx, dy] = [Math.sin(a), -Math.cos(a)]
        const half = (Math.abs(w * dx) + Math.abs(h * dy)) / 2
        return { type: 'linear', startX: 0.5 - (dx * half) / w, startY: 0.5 - (dy * half) / h, endX: 0.5 + (dx * half) / w, endY: 0.5 + (dy * half) / h, width: 1, stops: [stop(from, at / 100), stop(to, 1)] }
      },
    }
  }

  /** The layers an element is, placed in a board whose corner is at (ox, oy) of the page. */
  function layers(n, ox, oy) {
    if (n.kind === 'text') return texts(n, ox, oy)
    if (n.kind === 'svg') return [svg(n, ox, oy)]
    const at = { x: n.x - ox, y: n.y - oy }
    if (n.cls.includes('btn')) return [instance(pick(lib.button, { Kind: n.cls.includes('primary') ? 'primary' : 'default', Size: n.cls.includes('small') ? 'small' : 'regular', State: 'default' }), { ...at, edit: { label: { content: n.label } } })]
    if (n.cls.includes('word')) return [instance(lib.wordmark, { x: at.x, y: at.y + (n.h - num(34).n) / 2 })]

    const fill = n.css.backgroundImage === 'none' ? fillOf(paint(n.css.backgroundColor, SURFACES)) : gradientOf(n.css.backgroundImage)
    const [top] = n.borders
    const even = n.borders.every((b) => b.w === top.w && b.color === top.color)
    const round = n.css.borderRadius === '50%'
    if (n.cls.includes('spin')) {
      const w = top.w
      const r = n.w / 2 - w / 2
      const k = r * Math.SQRT1_2
      const c = n.w / 2
      return [board('Waiting', { ...at, w: n.w, h: n.h }, circle('ring', { w: n.w, h: n.h, stroke: strokeOf(n.borders[1].color, w) }), vector('turning', `M${c - k} ${c - k}A${r} ${r} 0 0 1 ${c + k} ${c - k}`, 1, { stroke: { ...strokeOf(top.color, w), align: 'center' } }))]
    }
    const stroke = even && top.w ? strokeOf(top.color, top.w, top.style === 'dashed' ? { style: 'dashed', dash: 4, dashGap: 3 } : {}) : undefined
    const cls = n.cls.find((c) => LAYERS[c])
    const layerName = n.cls.includes('sheet') ? null : LAYERS[cls]
    if (round) return [circle(layerName ?? 'Circle', { ...at, w: n.w, h: n.h, fill, stroke })]

    const state = n.cls.includes('board')
    const sides = even ? [] : n.borders.flatMap((b, i) => (b.w ? [[b, i]] : []))
    const shadow = n.css.boxShadow === 'none' ? undefined : 'shadow.card'
    const own = fill || stroke || sides.length || shadow || n.outline || layerName || state
    if (!own || n.tag === 'BODY') return n.children.flatMap((c) => layers(c, ox, oy))

    const kids = n.children.flatMap((c) => layers(c, n.x, n.y))
    for (const [b, i] of sides) {
      const flat = i % 2 === 0
      kids.push(rect('line', { x: i === 1 ? n.w - b.w : 0, y: i === 2 ? n.h - b.w : 0, w: flat ? n.w : b.w, h: flat ? b.w : n.h, fill: fillOf(paint(b.color, LINES)) }))
    }
    const radius = parseFloat(n.css.borderRadius) || undefined
    if (n.outline) {
      const d = n.outline.gap + n.outline.w
      kids.push(rect('focus ring', { x: -d, y: -d, w: n.w + 2 * d, h: n.h + 2 * d, radius: (radius ?? 0) + d, stroke: strokeOf(n.outline.color, n.outline.w) }))
    }
    const label = state ? n.children[0].label : (layerName ?? 'Box')
    return [board(label, { ...at, w: n.w, h: n.h, fill, stroke, shadow, radius: radiusOf(radius), clip: n.css.overflow === 'hidden' }, ...kids)]
  }

  return board(name, { w: root.w, h: root.h, fill: fillOf(paint(root.css.backgroundColor, SURFACES)) }, ...layers(root, 0, 0))
}
