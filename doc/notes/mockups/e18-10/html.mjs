// The mocks of mocks.mjs as HTML pages with the web app's own tokens, styles and fonts, from which
// design/generator/build-import-export.mjs makes design/import-export.penpot. draw.mjs draws the same mocks as SVG.
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { readFileSync } from 'node:fs'

const web = join(dirname(fileURLToPath(import.meta.url)), '../../../../web')
const css = (path) => readFileSync(join(web, path), 'utf8')
const fonts = ['inter/400', 'inter/500', 'inter/600', 'fraunces/400']
  .map((f) => `<link rel="stylesheet" href="${pathToFileURL(join(web, `node_modules/@fontsource/${f}.css`)).href}">`).join('')
const style = `
${css('app/assets/tokens.css')}
${css('app/assets/app.css')}
html, body { height: auto; overflow: visible; }
body { background: #dcd8e4; width: max-content; padding: 36px; }
b { font-weight: 600; } p, h1, h2, h3 { margin: 0; }
.sheet > h1 { font: 400 30px/1.1 var(--font-display); }
.sheet > .about { color: var(--muted); margin: 6px 0 26px; font-size: 15px; }
.row { display: flex; gap: 36px; align-items: flex-start; margin-bottom: 36px; }
.board > .cap { font: 600 14px var(--font-ui); margin-bottom: 3px; }
.board > .note { color: var(--muted); font-size: 13px; margin-bottom: 12px; min-height: 38px; }
.modal { background: var(--surface); border: 1px solid var(--line-field); border-radius: 12px; padding: 24px 26px; box-shadow: var(--shadow); display: grid; gap: 14px; }
.bar { display: flex; align-items: flex-start; gap: 10px; margin-bottom: 4px; } .bar svg { margin-top: 6px; flex: none; }
.bar h2 { font: 400 24px/1.15 var(--font-display); }
h3 { font: 500 12px/1 var(--font-ui); letter-spacing: .06em; text-transform: uppercase; color: var(--muted); }
.head { border-top: 1px solid var(--line); padding-top: 16px; }
.lead { color: var(--muted); } .small { font-size: 12.5px; color: var(--muted); }
.buttons { display: flex; gap: 10px; margin-top: 4px; } .btn { white-space: nowrap; font-size: 14px; }
.input { border: 1px solid var(--line-field); border-radius: 8px; padding: 8px 10px; font-size: 14px; color: var(--text); background: var(--surface); display: flex; justify-content: space-between; min-height: 38px; }
.fields { display: grid; grid-auto-flow: column; grid-auto-columns: 1fr; gap: 12px; }
.file { display: flex; gap: 12px; align-items: center; } .file b, .file small, .loss b, .loss small, .entry small { display: block; }
.file small, .entry small { font-size: 12px; color: var(--muted); }
.loss { display: flex; gap: 10px; align-items: flex-start; } .loss svg { flex: none; margin-top: 2px; } .loss b { font-weight: 500; } .loss small { font-size: 12.5px; color: var(--muted); }
.box { border-radius: 9px; padding: 10px 12px; font-size: 13px; display: flex; gap: 10px; align-items: center; background: #e3f2f0; }
.entry { padding: 4px 14px; } .entry.import { padding: 12px 14px; background: #fbf1f5; border: 1px solid #e3a9bf; border-radius: 10px; } .entry .more { color: var(--rose-dark); font-size: 13px; margin-top: 6px; }
`
const bold = (s) => s.replace(/\*\*(.+?)\*\*/g, '<b>$1</b>')
const APP = '<svg data-app="composes" viewBox="0 0 64 64" width="34" height="34" style="flex:none"></svg>'
const GRIP = `<svg viewBox="0 0 10 16" width="10" height="16">${[3, 8, 13].map((y) => [2.5, 7.5].map((x) => `<circle cx="${x}" cy="${y}" r="1.4" fill="#6d697a"/>`).join('')).join('')}</svg>`
const mark = (colour, d) => `<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="${colour}" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><circle cx="8" cy="8" r="7.2"/><path d="${d}"/></svg>`
const MARKS = {
  gone: mark('#b8386a', 'M4.6 8H11.4'),
  changed: mark('#5b4bc4', 'M4.4 9.2C6 5.8 7.3 6.6 8 8C8.7 9.4 10.2 10.2 11.6 6.8'),
  ok: mark('#0d7768', 'M4.8 8.2L7.1 10.5L11.3 5.7'),
}
const parts = {
  title: (s) => `<div class="bar">${GRIP}<h2>${s}</h2></div>`,
  p: (s) => `<p>${bold(s)}</p>`,
  lead: (s) => `<p class="lead">${bold(s)}</p>`,
  small: (s) => `<p class="small">${s}</p>`,
  file: (name, meta) => `<div class="file">${APP}<div><b>${name}</b><small>${meta}</small></div></div>`,
  fields: (...list) => `<div class="fields">${list.map(([label, value, select]) => `<div class="field">${label}<div class="input"><span>${value}</span>${select ? '<span class="lead">▾</span>' : ''}</div></div>`).join('')}</div>`,
  head: (s) => `<div class="head"><h3>${s}</h3></div>`,
  loss: (kind, what, why) => `<div class="loss">${MARKS[kind]}<div><b>${what}</b><small>${why}</small></div></div>`,
  ok: (s) => `<div class="box">${MARKS.ok}<span>${s}</span></div>`,
  buttons: (...names) => `<div class="buttons">${names.map((n, i) => `<span class="btn ${i ? '' : 'primary'}">${n}</span>`).join('')}</div>`,
  entry: (what, when, more) => `<div class="entry import"><p>${bold(what)}</p><small>${when}</small><p class="more">${more}</p></div>`,
  plain: (what, when) => `<div class="entry"><p>${bold(what)}</p><small>${when}</small></div>`,
}
const board = ({ cap, note, body, w }) => `<div class="board" style="width:${w}px"><p class="cap">${cap}</p><p class="note">${note}</p><div class="modal">${body.map(([name, ...args]) => parts[name](...args)).join('')}</div></div>`

/** One mock as `{ name, title, html }`. */
export function htmlOf({ name, title, about, rows }) {
  const sheet = `<div class="sheet"><h1>${title}</h1><p class="about">${about}</p>${rows.map((row) => `<div class="row">${row.map(board).join('')}</div>`).join('')}</div>`
  return { name, title, html: `<!doctype html><html lang="en" data-app="composes"><meta charset="utf-8"><title>${title}</title>${fonts}<style>${style}</style><body>${sheet}</body></html>` }
}
