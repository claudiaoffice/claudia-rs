// The pen of E18.10's mocks: plain SVG with the web app's fonts and colours. It runs in a browser page (build.mjs), which
// measures the text so that lines wrap as they will in the app.
export function draw({ title, about, rows }) {
  const INK = '#1f1a33', MUTED = '#6d697a', LINE = '#dfdde3', FIELD = '#948f9f', ROSE = '#b8386a', IRIS = '#5b4bc4', TEAL = '#0d7768'
  const canvas = document.createElement('canvas').getContext('2d')
  const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;')
  const width = (s, size, weight, font) => {
    canvas.font = `${weight} ${size}px ${font}`
    return canvas.measureText(s).width
  }
  /** Text from the baseline-free top `y`, wrapped to `max`; **words** are bold. Gives the svg and the next free y. */
  const text = (s, x, y, max, { size = 14, weight = 400, font = 'Inter', fill = INK, lead = 1.45, spacing = 0 } = {}) => {
    const words = s.split('**').flatMap((part, i) => part.split(/(?<= )/).filter(Boolean).map((w) => ({ w, b: i % 2 ? 600 : weight })))
    const lines = [[]]
    let used = 0
    for (const { w, b } of words) {
      const wide = width(w.trimEnd(), size, b, font) + spacing * w.length
      if (used + wide > max && lines.at(-1).length) { lines.push([]); used = 0 }
      lines.at(-1).push({ w, b })
      used += width(w, size, b, font) + spacing * w.length
    }
    const step = size * lead
    const svg = lines.map((line, i) => {
      const spans = line.map(({ w, b }) => (b === weight ? esc(w) : `<tspan font-weight="${b}">${esc(w)}</tspan>`)).join('')
      return `<text x="${x}" y="${(y + i * step + size * 1.08).toFixed(1)}" font-family="${font}" font-size="${size}" font-weight="${weight}" fill="${fill}"${spacing ? ` letter-spacing="${spacing}"` : ''} xml:space="preserve">${spans}</text>`
    }).join('')
    return { svg, y: y + lines.length * step }
  }
  const rect = (x, y, w, h, r, fill, stroke = 'none', sw = 1) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${fill}" stroke="${stroke}" stroke-width="${sw}"/>`
  const icon = (x, y, s) => `<svg x="${x}" y="${y}" width="${s}" height="${s}" viewBox="0 0 64 64"><rect x="2" y="2" width="60" height="60" rx="15" fill="#D6477A"/><path d="M32 11 L42 32 L32 46 L22 32 Z" fill="#fff"/><circle cx="32" cy="29" r="2.6" fill="#D6477A"/><path d="M32 31.5V46" stroke="#D6477A" stroke-width="1.8"/><path d="M16 52H48" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".55"/></svg>`
  const mark = {
    gone: (x, y) => `<circle cx="${x + 8}" cy="${y + 10}" r="7.25" fill="none" stroke="${ROSE}" stroke-width="1.5"/><path d="M${x + 4.6} ${y + 10}h6.8" stroke="${ROSE}" stroke-width="1.6" stroke-linecap="round"/>`,
    changed: (x, y) => `<circle cx="${x + 8}" cy="${y + 10}" r="7.25" fill="none" stroke="${IRIS}" stroke-width="1.5"/><path d="M${x + 4.4} ${y + 11.2}c1.6-3.4 2.9-2.6 3.6-1.2s2.2 2.2 3.6-1.2" fill="none" stroke="${IRIS}" stroke-width="1.6" stroke-linecap="round"/>`,
    ok: (x, y) => `<circle cx="${x + 8}" cy="${y + 10}" r="7.25" fill="none" stroke="${TEAL}" stroke-width="1.5"/><path d="M${x + 4.8} ${y + 10.2}l2.3 2.3 4.2-4.8" fill="none" stroke="${TEAL}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>`,
  }
  // the parts of a dialog: each takes (x, y, w) and gives {svg, y}
  const parts = {
    title: (s) => (x, y, w) => {
      const dots = [3, 8, 13].flatMap((d) => [2.5, 7.5].map((c) => `<circle cx="${x + c}" cy="${y + 10 + d}" r="1.4" fill="${MUTED}"/>`)).join('')
      const t = text(s, x + 20, y, w - 20, { size: 24, font: 'Fraunces', lead: 1.15 })
      return { svg: dots + t.svg, y: t.y + 6 }
    },
    p: (s) => (x, y, w) => text(s, x, y, w),
    lead: (s) => (x, y, w) => text(s, x, y, w, { fill: MUTED }),
    small: (s) => (x, y, w) => text(s, x, y, w, { size: 12.5, fill: MUTED }),
    file: (name, meta) => (x, y, w) => {
      const a = text(name, x + 46, y - 1, w - 46, { weight: 600 })
      const b = text(meta, x + 46, a.y, w - 46, { size: 12, fill: MUTED })
      return { svg: icon(x, y, 34) + a.svg + b.svg, y: Math.max(b.y, y + 36) }
    },
    fields: (...list) => (x, y, w) => {
      const each = (w - 12 * (list.length - 1)) / list.length
      const svg = list.map(([label, value, select], i) => {
        const left = x + i * (each + 12)
        const arrow = select ? `<path d="M${left + each - 20} ${y + 37}l4 4.5 4-4.5" fill="none" stroke="${MUTED}" stroke-width="1.5"/>` : ''
        return text(label, left, y, each, { size: 12, fill: MUTED }).svg + rect(left + 0.5, y + 21, each - 1, 36, 8, '#fff', FIELD) + text(value, left + 11, y + 29, each - 30).svg + arrow
      }).join('')
      return { svg, y: y + 57 }
    },
    head: (s) => (x, y, w) => {
      const t = text(s.toUpperCase(), x, y + 14, w, { size: 12, weight: 500, fill: MUTED, spacing: 0.7 })
      return { svg: `<path d="M${x} ${y + 0.5}h${w}" stroke="${LINE}"/>` + t.svg, y: t.y - 2 }
    },
    loss: (kind, what, why) => (x, y, w) => {
      const a = text(what, x + 27, y, w - 27, { weight: 500 })
      const b = text(why, x + 27, a.y, w - 27, { size: 12.5, fill: MUTED })
      return { svg: mark[kind](x, y) + a.svg + b.svg, y: b.y - 2 }
    },
    ok: (s) => (x, y, w) => {
      const t = text(s, x + 40, y + 10, w - 54, { size: 13 })
      return { svg: rect(x, y, w, t.y - y + 10, 9, '#e3f2f0') + mark.ok(x + 13, y + 9.5) + t.svg, y: t.y + 10 }
    },
    buttons: (...names) => (x, y) => {
      let left = x
      const svg = names.map((name, i) => {
        const w = Math.round(width(name, 14, 500, 'Inter')) + 34
        const out = rect(left + 0.5, y + 4.5, w - 1, 33, 16.5, i ? '#fff' : INK, i ? FIELD : INK) + text(name, left + 17, y + 11, 300, { weight: 500, fill: i ? INK : '#f7f3ec' }).svg
        left += w + 10
        return out
      }).join('')
      return { svg, y: y + 38 }
    },
    entry: (what, when, more) => (x, y, w) => {
      const a = text(what, x + 14, y + 12, w - 28)
      const b = text(when, x + 14, a.y, w - 28, { size: 12, fill: MUTED })
      const c = text(more, x + 14, b.y + 6, w - 28, { size: 13, fill: ROSE })
      return { svg: rect(x + 0.5, y + 0.5, w - 1, c.y - y + 11, 10, '#fbf1f5', '#e3a9bf') + a.svg + b.svg + c.svg, y: c.y + 12 }
    },
    plain: (what, when) => (x, y, w) => {
      const a = text(what, x + 14, y + 4, w - 28)
      const b = text(when, x + 14, a.y, w - 28, { size: 12, fill: MUTED })
      return { svg: a.svg + b.svg, y: b.y + 2 }
    },
  }
  const dialog = (list, x, y, w) => {
    let at = y + 24
    let svg = ''
    for (const [name, ...args] of list) {
      const part = parts[name](...args)(x + 26, at, w - 52)
      svg += part.svg
      at = part.y + 14
    }
    const h = at - 14 + 24 - y
    return { svg: `<g filter="url(#shadow)">${rect(x + 0.5, y + 0.5, w - 1, h, 12, '#fff', FIELD)}</g>${svg}`, h }
  }
  const PAD = 36, GAP = 36
  let svg = '', y = PAD, right = 0
  const h1 = text(title, PAD, y, 1500, { size: 30, font: 'Fraunces', lead: 1.15 })
  const sub = text(about, PAD, h1.y + 6, 1380, { size: 15, fill: MUTED })
  svg += h1.svg + sub.svg
  y = sub.y + 24
  for (const row of rows) {
    let x = PAD, tall = 0
    const caps = row.map(({ note, w }) => text(note, 0, 0, w, { size: 13 }).y)
    const noteHeight = Math.max(...caps)
    for (const { cap, note, body, w } of row) {
      svg += text(cap, x, y, w, { weight: 600 }).svg + text(note, x, y + 22, w, { size: 13, fill: MUTED }).svg
      const d = dialog(body, x, y + 22 + noteHeight + 10, w)
      svg += d.svg
      tall = Math.max(tall, 32 + noteHeight + d.h)
      x += w + GAP
    }
    right = Math.max(right, x - GAP + PAD)
    y += tall + 36
  }
  right = Math.max(right, PAD * 2 + 700)
  return { width: Math.ceil(right), height: Math.ceil(y), svg }
}
