// The mock of E18.15 (Taiga #1253): the windows of creates and computes before slides and tables are built, and choosing the
// kind of a new document. HTML with the web app's own tokens, styles and fonts; build.mjs makes the PNG.
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { readFileSync } from 'node:fs'

const ICONS = {
  composes: '<rect x="2" y="2" width="60" height="60" rx="15" fill="#D6477A"/><path d="M32 11 L42 32 L32 46 L22 32 Z" fill="#fff"/><circle cx="32" cy="29" r="2.6" fill="#D6477A"/><path d="M32 31.5 L32 46" stroke="#D6477A" stroke-width="1.8" stroke-linecap="round"/><path d="M16 52 H48" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".55"/>',
  creates: '<rect x="2" y="2" width="60" height="60" rx="15" fill="#F2A057"/><path fill="#fff" fill-rule="evenodd" d="M14 18 H50 V46 H14 Z M32 22 A8 8 0 1 0 32 38 A8 8 0 1 0 32 22 Z"/>',
  computes: '<rect x="2" y="2" width="60" height="60" rx="15" fill="#13917F"/><path d="M16 24 H48" stroke="#fff" stroke-width="5" stroke-linecap="round"/><path d="M16 41 C24 33 30 49 38 41 C42 37 45 38 48 40" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>',
}
const icon = (app, size) => `<svg viewBox="0 0 64 64" width="${size}" height="${size}">${ICONS[app]}</svg>`
const MENUS = ['File', 'Edit', 'Insert', 'Format', 'View', 'Tools', 'Preferences', 'Help']
const PEOPLE = { Ana: '#d6477a', Ben: '#2f7ec4' }

const style = `
html, body { height: auto; overflow: visible; }
body { background: #dcd8e4; width: max-content; padding: 36px; margin: 0; }
p, h1, h2, h3 { margin: 0; }
.sheet > h1 { font: 400 30px/1.1 var(--font-display); }
.about { color: var(--muted); margin: 6px 0 28px; font-size: 15px; }
.row { display: flex; gap: 36px; align-items: flex-start; margin-bottom: 36px; }
.cap { font: 600 14px var(--font-ui); margin-bottom: 3px; }
.note { color: var(--muted); font-size: 13px; line-height: 1.4; margin-bottom: 12px; min-height: 37px; }
.window { position: relative; height: 520px; display: grid; grid-template-rows: 52px 32px minmax(0, 1fr); background: var(--page); border: 1px solid var(--line-field); border-radius: 12px; overflow: hidden; }
.top { display: flex; align-items: center; gap: 24px; padding: 0 16px; background: var(--surface); border-bottom: 1px solid var(--line); }
.brand { display: flex; align-items: center; gap: 14px; } .mark { font: 400 34px/1 var(--font-hand); }
.app { display: inline-flex; align-items: center; gap: 7px; font-weight: 500; padding-left: 14px; border-left: 1px solid var(--line); }
.doc { font: 500 19px/1 var(--font-display); flex: 1; }
.people { display: flex; } .people span { width: 28px; height: 28px; border-radius: 50%; display: grid; place-items: center; font: 500 12px var(--font-ui); color: #fff; border: 2px solid var(--surface); margin-left: -6px; }
.menus { display: flex; gap: 2px; padding: 2px 10px; background: var(--surface); border-bottom: 1px solid var(--line); } .menus span { padding: 4px 10px; }
.main { display: grid; grid-template-columns: minmax(0, 1fr) 290px; min-height: 0; }
.page { display: grid; place-content: center; justify-items: center; text-align: center; gap: 10px; padding: 24px; }
.page h2 { font: 400 24px/1.2 var(--font-display); margin-top: 6px; } .page p { color: var(--muted); max-width: 380px; line-height: 1.5; }
.panel { background: var(--ink); color: #e6e0f5; display: grid; grid-template-rows: auto minmax(0, 1fr) minmax(0, 1fr); }
.tabs { display: flex; padding: 8px 10px 0; } .tabs span { flex: 1; text-align: center; padding: 7px 4px; border-radius: 8px 8px 0 0; font: 500 11.5px var(--font-ui); color: rgb(230 224 245 / 60%); } .tabs .on { background: rgb(255 255 255 / 7%); color: #fff; }
.panel section { padding: 12px 14px; } .panel section + section { border-top: 1px solid rgb(231 225 244 / 14%); }
.panel h3 { font: 500 11px var(--font-ui); letter-spacing: .08em; text-transform: uppercase; color: rgb(230 224 245 / 62%); margin-bottom: 8px; }
.line { display: grid; grid-template-columns: 9px 1fr auto; gap: 8px; align-items: baseline; font: 400 12px var(--font-mono); } .line i { width: 7px; height: 7px; border-radius: 50%; } .line time { color: rgb(230 224 245 / 60%); }
.quiet { color: rgb(230 224 245 / 55%); font-size: 12.5px; line-height: 1.5; }
.toast { position: absolute; left: 50%; bottom: 40px; transform: translateX(-50%); white-space: nowrap; background: var(--ink); color: var(--paper); padding: 9px 16px; border-radius: 999px; box-shadow: var(--shadow); }
.card { background: var(--surface); border: 1px solid var(--line-field); border-radius: 12px; padding: 22px 24px; display: grid; gap: 14px; }
.card h3 { font: 400 20px/1.2 var(--font-display); }
.field { display: grid; gap: 5px; font-size: 13px; color: var(--muted); } .input { border: 1px solid var(--line-field); border-radius: 8px; padding: 8px 10px; font-size: 14px; color: var(--text); }
.two { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
.kinds { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; } .kinds span { display: flex; align-items: center; justify-content: center; gap: 8px; padding: 9px; border: 1px solid var(--line-field); border-radius: 10px; font-weight: 500; } .kinds .on { border: 2px solid var(--iris); padding: 8px; background: #efedfa; }
.create { justify-self: start; background: var(--ink); color: var(--paper); border-radius: 999px; padding: 9px 18px; font-weight: 500; }
.item { display: grid; grid-template-columns: 30px 1fr; gap: 12px; align-items: center; padding: 9px 0; } .item + .item { border-top: 1px solid var(--line); } .item b { display: block; font-weight: 500; } .item small { color: var(--muted); font-size: 12.5px; }
`
const panel = `<div class="panel"><div class="tabs"><span class="on">History &amp; Chat</span><span>Help</span></div>
<section><h3>History 1</h3><div class="line"><i style="background:${PEOPLE.Ana}"></i><span>Ana created the document</span><time>14:04</time></div></section>
<section><h3>Chat</h3><p class="quiet">Write to everybody, or @ai to ask the ai.</p></section></div>`
const windowOf = ({ app, doc, people, title, words, toast }) => `<div class="window">
<div class="top"><div class="brand"><span class="mark">claudia</span><span class="app">${icon(app, 22)} ${app}</span></div><span class="doc">${doc}</span><div class="people">${people.map((p) => `<span style="background:${PEOPLE[p]}">${p[0]}</span>`).join('')}</div></div>
<div class="menus">${MENUS.map((m) => `<span>${m}</span>`).join('')}</div>
<div class="main"><div class="page">${icon(app, 56)}<h2>${title}</h2><p>${words}</p></div>${panel}</div>
${toast ? `<div class="toast">${toast}</div>` : ''}</div>`
const board = (cap, note, w, body) => `<div style="width:${w}px"><p class="cap">${cap}</p><p class="note">${note}</p>${body}</div>`

const slides = { app: 'creates', doc: 'Pitch', people: ['Ana'], title: 'Slides are not in this build yet', words: 'This document is kept, and it can already be shared. Its slides come with a later version of claudia.' }
const table = { app: 'computes', doc: 'Budget', people: ['Ana', 'Ben'], title: 'Tables are not in this build yet', words: 'This document is kept, and it can already be shared. Its sheets come with a later version of claudia.' }
const kinds = [['composes', 'Text'], ['computes', 'Table'], ['creates', 'Slides']]
const create = `<div class="card"><h3>Or start a new one</h3><div class="kinds">${kinds.map(([app, word], i) => `<span class="${i ? '' : 'on'}">${icon(app, 20)} ${word}</span>`).join('')}</div>
<div class="field">Document<div class="input">Thesis</div></div><div class="two"><div class="field">Your name<div class="input">Ana</div></div><div class="field">Password<div class="input">••••••••••</div></div></div><span class="create">Create document</span></div>`
const list = `<div class="card"><h3>This place</h3><div>${[['creates', 'Pitch', 'Slides · just now'], ['computes', 'Budget', 'Table · 5 minutes ago'], ['composes', 'Thesis', 'Text · yesterday']].map(([app, name, meta]) => `<div class="item">${icon(app, 28)}<div><b>${name}</b><small>${meta}</small></div></div>`).join('')}</div></div>`

const body = `<div class="sheet"><h1>E18.15 · Text, tables and slides on one device</h1>
<p class="about">Taiga #1253 · the windows of creates and computes until slides (E18.6) and sheets (E18.7) are built</p>
<div class="row">${board('A · Ana created the slides “Pitch”', 'The usual window with all its menus and the history. There is no toolbar, as there is nothing it could change yet.', 860, windowOf(slides))}
${board('B · A table, with Ben here too', 'The same page in computes. The words are true for everybody, also for somebody who may only look.', 860, windowOf(table))}</div>
<div class="row">${board('C · Ana chooses Edit ▸ New Slide', 'The notice that composes shows already. Nothing changes, and the history has no new line.', 860, windowOf({ ...slides, toast: 'This is not in this build yet.' }))}
${board('D · Creating', 'Text is chosen at first, so a text takes as few clicks as today.', 412, create)}
${board('E · The front page', 'Each document with its icon and its kind.', 412, list)}</div></div>`

/** The mock as a page, with the styles and fonts of the web app in `web`, whose packages are in `packages`. */
export function pageOf(web, packages) {
  const css = (path) => readFileSync(join(web, path), 'utf8')
  const fonts = ['inter/400', 'inter/500', 'inter/600', 'fraunces/400', 'fraunces/500', 'jetbrains-mono/400', 'sacramento/400']
    .map((font) => `<link rel="stylesheet" href="${pathToFileURL(join(packages, 'node_modules/@fontsource', `${font}.css`)).href}">`).join('')
  return `<!doctype html><html lang="en" data-app="composes"><meta charset="utf-8"><title>E18.15</title>${fonts}<style>${css('app/assets/tokens.css')}${css('app/assets/app.css')}${style}</style><body>${body}</body></html>`
}
