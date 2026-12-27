// The mocks of E18.14 (Taiga #1204), drawn with the web app's own tokens, styles and fonts, as HTML pages.
// build.mjs makes the PNGs of them; design/generator/build-sharing.mjs makes design/sharing.penpot.
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { readFileSync } from 'node:fs'

const here = dirname(fileURLToPath(import.meta.url))
const web = join(here, '../../../../web')
const url = (path) => pathToFileURL(join(web, path)).href
const css = (path) => readFileSync(join(web, path), 'utf8')

const fonts = [
  ...['400', '500', '600'].map((w) => `inter/${w}.css`),
  'fraunces/400.css', 'jetbrains-mono/400.css', 'jetbrains-mono/500.css', 'sacramento/400.css',
].map((f) => `<link rel="stylesheet" href="${url(`node_modules/@fontsource/${f}`)}">`).join('')

const style = `
${css('app/assets/tokens.css')}
${css('app/assets/app.css')}
html, body { height: auto; overflow: visible; }
body { background: #dcd8e4; width: max-content; padding: 36px; }
b { font-weight: 600; } p, h1, h2, h3, ul { margin: 0; padding: 0; } ul { list-style: none; }
.sheet > h1 { font: 400 30px/1.1 var(--font-display); }
.sheet > .about { color: var(--muted); margin: 6px 0 26px; font-size: 15px; }
.row { display: flex; gap: 36px; align-items: flex-start; margin-bottom: 34px; }
.board > .cap { font: 600 14px var(--font-ui); margin-bottom: 3px; }
.board > .note { color: var(--muted); font-size: 13px; margin-bottom: 12px; max-width: 440px; min-height: 38px; }
.board.wide > .note { max-width: 900px; min-height: 0; }
.modal { width: 440px; background: var(--surface); border: 1px solid var(--line-field); border-radius: 12px; padding: 24px 26px; box-shadow: var(--shadow); display: grid; gap: 14px; }
.modal.w { width: 470px; }
.bar { display: flex; align-items: center; gap: 10px; } .grip { fill: var(--muted); }
.bar h2 { font: 400 24px/1.1 var(--font-display); }
h3 { font: 500 12px/1 var(--font-ui); letter-spacing: .06em; text-transform: uppercase; color: var(--muted); }
.lead { color: var(--muted); } .small { font-size: 12.5px; }
.buttons { display: flex; gap: 10px; align-items: center; } .btn { white-space: nowrap; font-size: 14px; display: inline-flex; align-items: center; }
.btn.small { padding: 5px 11px; font-size: 12.5px; }
.sec { display: grid; gap: 10px; } .sec.line { border-top: 1px solid var(--line); padding-top: 14px; }
.roster { display: grid; gap: 9px; } .roster li { display: flex; align-items: center; gap: 10px; } .who { flex: 1; } .who small { color: var(--muted); font-size: 12px; display: block; }
.sel { border: 1px solid var(--line-field); border-radius: 8px; padding: 5px 9px; font-size: 13px; display: inline-flex; gap: 8px; align-items: center; background: var(--surface); }
.input { border: 1px solid var(--line-field); border-radius: 8px; padding: 8px 10px; font-size: 14px; color: var(--text); background: var(--surface); display: flex; justify-content: space-between; align-items: center; min-height: 38px; }
.input.focus { outline: 2px solid var(--iris); outline-offset: 1px; } .input.bad { border-color: var(--rose-dark); }
.input.ph { color: var(--muted); } .input .mono { font-size: 14px; letter-spacing: .04em; }
.two { display: grid; grid-template-columns: 1fr 130px; gap: 10px; }
.box { border-radius: 9px; padding: 10px 12px; font-size: 13px; display: flex; gap: 10px; align-items: flex-start; }
.box svg { flex: none; margin-top: 1px; }
.box.warn { background: color-mix(in srgb, var(--apricot) 20%, white); } .box.info { background: color-mix(in srgb, var(--iris) 9%, white); }
.box.ok { background: color-mix(in srgb, var(--teal) 12%, white); } .box.err { background: color-mix(in srgb, var(--rose) 11%, white); }
.code { display: flex; align-items: center; justify-content: space-between; background: color-mix(in srgb, var(--iris) 8%, white); border-radius: 12px; padding: 16px 18px; }
.code b { font: 500 29px/1 var(--font-mono); letter-spacing: .06em; }
.error { color: var(--rose-dark); font-size: 13px; }
.link { color: var(--app-text); text-decoration: underline; font-size: 13px; }
.pick { display: grid; gap: 7px; } .opt { display: flex; align-items: center; gap: 11px; border: 1px solid var(--line-field); border-radius: 10px; padding: 9px 12px; }
.opt.on { border: 2px solid var(--ink); padding: 8px 11px; } .opt .t { flex: 1; } .opt small { display: block; color: var(--muted); font-size: 12px; }
.radio { width: 15px; height: 15px; border: 1.5px solid var(--line-field); border-radius: 50%; flex: none; } .on > .radio { border: 5px solid var(--ink); }
.st { display: inline-flex; gap: 6px; align-items: center; font-size: 12px; color: var(--muted); white-space: nowrap; }
.d { width: 9px; height: 9px; border-radius: 50%; flex: none; display: inline-block; } .d.on { background: var(--teal); } .d.off { border: 1.5px solid var(--line-field); } .d.alert { background: var(--rose); }
.spin { width: 17px; height: 17px; border-radius: 50%; border: 2.5px solid var(--faint); border-top-color: var(--iris); flex: none; }
/* front page */
.page { background: linear-gradient(160deg, var(--paper) 55%, var(--mist)); border-radius: 12px; padding: 6px 26px 28px; width: 1052px; border: 1px solid var(--line); }
.word { font: 400 34px/1.35 var(--font-hand); }
.card { display: flex; background: var(--surface); border-radius: 18px; overflow: hidden; box-shadow: var(--shadow); }
.side { width: 252px; flex: none; padding: 14px 10px; background: var(--mist); border-right: 1px solid var(--line); }
.side.alone { border-radius: 12px; border: 1px solid var(--line); width: 262px; }
.st-title { padding: 4px 8px 8px; font: 600 12px var(--font-ui); color: var(--muted); } .st-title.next { margin-top: 18px; }
.srv { display: flex; align-items: center; gap: 9px; padding: 8px 9px; border-radius: 9px; } .srv.cur { background: var(--app-soft); }
.srv .t { flex: 1; min-width: 0; } .srv b { font: 500 13.5px var(--font-ui); display: block; } .srv small { font-size: 11.5px; color: var(--muted); display: block; } .srv small.mono { font-family: var(--font-mono); }
.act { width: 24px; height: 24px; display: grid; place-items: center; color: var(--muted); flex: none; }
.dash { border: 1px dashed var(--line-field); border-radius: 9px; padding: 8px 10px; color: var(--muted); font: 500 13px var(--font-ui); }
.main { flex: 1; padding: 30px 36px; min-width: 0; } .main h1 { font: 400 40px/1.1 var(--font-display); margin-bottom: 8px; } .sub { color: var(--muted); margin-bottom: 20px; }
.tools { display: flex; gap: 12px; margin-bottom: 20px; } .tools .input { flex: 1; border-radius: 9px; }
.cols { display: grid; grid-template-columns: 1.2fr 1fr; gap: 30px; } .form { display: grid; gap: 12px; align-content: start; }
.list { display: grid; gap: 7px; align-content: start; } .list h3 { margin-bottom: 5px; }
.doc { display: flex; gap: 10px; align-items: center; border: 1px solid var(--line-field); border-radius: 10px; padding: 8px 12px; } .doc.cur { border-color: var(--app); background: var(--app-soft); } .doc b { font-weight: 500; display: block; } .doc small { color: var(--muted); font-size: 12px; }
/* document window */
.win { width: 940px; height: 560px; background: var(--paper); border: 1px solid var(--line-field); border-radius: 12px; overflow: hidden; position: relative; }
.top { background: var(--surface); border-bottom: 1px solid var(--line); padding: 9px 16px; display: flex; gap: 16px; align-items: center; } .top .menu { color: var(--muted); font-size: 13px; display: flex; gap: 14px; flex: 1; }
.paper { width: 560px; margin: 26px 0 0 60px; background: #fff; box-shadow: var(--shadow); height: 520px; padding: 54px 60px; font: 16px/1.6 var(--font-display); } .paper h4 { font: 400 27px var(--font-display); margin: 0 0 12px; }
.toast { width: 372px; background: var(--surface); border: 1px solid var(--line-field); border-radius: 12px; box-shadow: var(--shadow); padding: 16px 18px; display: grid; gap: 11px; } .win .toast { position: absolute; right: 18px; bottom: 18px; }
.toast .h { display: flex; gap: 11px; align-items: center; font-size: 14.5px; }
.over { position: absolute; inset: 0; background: color-mix(in srgb, var(--paper) 92%, transparent); display: grid; place-items: center; }
.gone { width: 540px; display: grid; gap: 13px; justify-items: center; text-align: center; } .gone h2 { font: 400 27px/1.2 var(--font-display); }
.toast.full { width: auto; margin-bottom: 20px; border-color: var(--iris); }
`
const ICON = {
  text: '<rect x="2" y="2" width="60" height="60" rx="15" fill="#D6477A"/><path d="M32 11 L42 32 L32 46 L22 32 Z" fill="#fff"/><circle cx="32" cy="29" r="2.6" fill="#D6477A"/><path d="M32 31.5V46" stroke="#D6477A" stroke-width="1.8"/><path d="M16 52H48" stroke="#fff" stroke-width="3" stroke-linecap="round" opacity=".55"/>',
  table: '<rect x="2" y="2" width="60" height="60" rx="15" fill="#13917F"/><path d="M16 24H48" stroke="#fff" stroke-width="5" stroke-linecap="round"/><path d="M16 41C24 33 30 49 38 41C42 37 45 38 48 40" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round"/>',
}
const app = (kind, size = 22) => `<svg data-app="${{ text: 'composes', table: 'computes' }[kind]}" viewBox="0 0 64 64" width="${size}" height="${size}" style="flex:none">${ICON[kind]}</svg>`
const grip = '<svg class="grip" viewBox="0 0 10 16" width="10" height="16">' + [3, 8, 13].map((y) => `<circle cx="2.5" cy="${y}" r="1.4"/><circle cx="7.5" cy="${y}" r="1.4"/>`).join('') + '</svg>'
const pen = '<span class="act"><svg data-glyph="pencil" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 013 3L7 19l-4 1 1-4z"/></svg></span>'
const info = '<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="12" cy="12" r="9.5"/><path d="M12 11v6M12 7v.2"/></svg>'
const eye = '<svg data-glyph="eye" width="20" height="14" viewBox="0 0 20 14" fill="none" stroke="currentColor" stroke-width="1.5" style="color:var(--muted)"><path d="M1 7c3.6-6.6 14.4-6.6 18 0-3.6 6.6-14.4 6.6-18 0z"/><circle cx="10" cy="7" r="2.6"/></svg>'
const btn = (text, kind = '') => `<span class="btn ${kind}">${text}</span>`
const buttons = (...b) => `<div class="buttons">${b.join('')}</div>`
const box = (kind, text) => `<div class="box ${kind}">${info}<div>${text}</div></div>`
const field = (label, value, cls = '') => `<div class="field">${label}<div class="input ${cls}">${value}</div></div>`
const select = (v) => `<span class="sel">${v} <span style="color:var(--muted)">▾</span></span>`
const modal = (title, body, cls = '') => `<div class="modal ${cls}"><div class="bar">${grip}<h2>${title}</h2></div>${body}</div>`
const board = (cap, note, body, cls = '') => `<div class="board ${cls}"><p class="cap">${cap}</p><p class="note">${note}</p>${body}</div>`
const row = (...b) => `<div class="row">${b.join('')}</div>`
const doc = (kind, name, meta, cur) => `<div class="doc ${cur ? 'cur' : ''}">${app(kind)}<span><b>${name}</b><small>${meta}</small></span></div>`

// --- 1 Share ---------------------------------------------------------------------------------------------------------
const plain = box('warn', 'The file itself isn’t encrypted yet. Anyone who gets hold of the file can read it, without a password.')
const recovery = `<div class="sec line"><h3>Recovery key</h3><p class="lead small">If somebody forgets their password, the recovery key lets them choose a new one.</p>${buttons(btn('Make a new recovery key'))}</div>`
const ana = '<li><span class="who">Ana · you</span><span class="lead">owner</span></li>'
const invite = (name, ph) => `<div class="sec line"><h3>Invite someone</h3><div class="two">${field('Name', name, ph ? 'ph focus' : '')}${field('May', 'edit <span style="color:var(--muted)">▾</span>')}</div><p class="lead small">claudia gives you a one-time code to pass on. The password is chosen by the person you invite; you never see it.</p>${buttons(btn('Invite', 'primary'), btn('Done'))}</div>`
const code = (c, b) => `<div class="code"><b>${c}</b>${btn(b, 'small')}</div>`
const share = [
  row(
    board('A · Inviting', 'File ▸ Manage ▸ Share… Only a name and a role: the password field of today is gone.', modal('Share this document', `<div class="sec"><h3>People in this document</h3><ul class="roster">${ana}</ul></div>${invite('Ben')}${plain}${recovery}`)),
    board('B · The one-time code', 'Shown once, right after Invite. #1218 starts here, with Send it to a device…', modal('Ben is invited', `<p>Tell Ben this code yourself, by phone for example:</p>${code('K7QM-4PXR', 'Copy')}<p class="lead">Ben opens “Thesis” with the name <b style="color:var(--text)">Ben</b> and this code, and chooses a password. The code works once.</p>${box('info', 'The code is shown only now, and is not sent with the document. If it gets lost, make a new one in Share.')}<div class="sec line"><p>Ben also needs the document itself.</p>${buttons(btn('Send it to a device…', 'primary'), btn('Done'))}</div>`)),
    board('C · Ben hasn’t opened it yet', 'The list says who still has a code. Once Ben has chosen a password, the second line and New code… are gone.', modal('Share this document', `<div class="sec"><h3>People in this document</h3><ul class="roster">${ana}<li><span class="who">Ben<small>invited, hasn’t opened it yet</small></span>${select('edit')}${btn('New code…', 'small')}${btn('Remove', 'small')}</li><li><span class="who">Carla</span>${select('only look')}${btn('Remove', 'small')}</li></ul></div>${invite('Name', true)}${plain}${recovery}`, 'w')),
  ),
  row(
    board('D · The code got lost', 'Asks first, because the old code goes.', modal('Make a new code for Ben?', `<p>The old code stops working. On a device that isn’t connected right now, it stops working once that device is connected again.</p>${buttons(btn('Cancel'), btn('Make a new code', 'primary'))}`)),
    board('E · The new code', 'The same window as B.', modal('A new code for Ben', `<p>Tell Ben this code yourself.</p>${code('T3HW-9NVC', 'Copy')}<p class="lead">It works once and is shown only now.</p>${buttons(btn('Done', 'primary'))}`)),
    board('F · A name that is taken', 'Names are unique in a document.', modal('Share this document', `<div class="sec"><h3>Invite someone</h3><div class="two">${field('Name', 'Ben', 'bad')}${field('May', 'edit <span style="color:var(--muted)">▾</span>')}</div><p class="error">There is already a Ben in this document. Choose another name, such as “Ben K”.</p>${buttons(btn('Invite', 'primary'), btn('Done'))}</div>`)),
  ),
  row(
    board('G · The code was used twice', 'Two devices used Ben’s code before Ana’s had seen either. Neither counts, as claudia can’t tell which one was Ben.', modal('Share this document', `<div class="sec"><h3>People in this document</h3><ul class="roster">${ana}<li><span class="who">Ben<small style="color:var(--rose-dark)">code used twice, nobody got in</small></span><span class="lead">edit</span>${btn('New code…', 'small')}</li></ul></div>${box('err', '<b style="font-weight:500">Ben’s code was used on two devices.</b><br>One of them may not be Ben’s, so claudia let neither in. Ask Ben about it, then make a new code.')}${invite('Name', true)}${plain}`, 'w')),
  ),
]

// --- front page ------------------------------------------------------------------------------------------------------
const srv = (dot, name, sub, extra = '', cur = false, mono = false) => `<div class="srv ${cur ? 'cur' : ''}"><span class="d ${dot}"></span><span class="t"><b>${name}</b><small class="${mono ? 'mono' : ''}">${sub}</small></span>${extra}</div>`
const sidebar = (mine, addr, others, cur = true) => `<p class="st-title">This place</p>${srv('on', mine, addr, btn('Copy', 'small') + pen, cur, true)}<p style="padding:2px 9px 0 27px;font-size:11.5px;color:var(--muted)">Tell this address to someone who wants to send you a document.</p>${others ? `<p class="st-title next">Other places</p>${others}` : ''}<p class="st-title next">Collections</p><div class="dash">+ New collection</div>`
const front = (side, main) => `<div class="page"><div class="word">claudia</div><div class="card"><div class="side">${side}</div><div class="main">${main}</div></div></div>`
const tools = (place) => `<div class="tools"><div class="input ph">Search Mine and ${place}</div>${btn('Open a File…')}</div>`
const signIn = (d, n) => `<div class="form">${field('Document', d)}${field('Your name', n)}${field('Password', `<span></span>${eye}`)}${buttons(btn('Open', 'primary'))}<p style="display:grid;gap:7px;justify-items:start"><span class="link">I have a one-time code</span><span class="link">I forgot my password</span></p></div>`
const overWindow = (title, says, ways) => `<div class="win" style="height:420px"><div class="top">${app('text')}<b style="font-weight:500">Thesis</b><span class="menu"><span>File</span><span>Edit</span><span>View</span><span>Insert</span><span>Format</span><span>Tools</span><span>Help</span></span><span class="lead">Ben</span></div><div class="paper" style="height:320px"><h4>Thesis</h4>Rivers carry more than water. Every flood leaves behind a layer that can be read like the page of a diary.</div><div class="over"><div class="gone"><h2>${title}</h2>${says.map((p) => `<p>${p}</p>`).join('')}<div class="buttons">${ways}</div></div></div></div>`
const pwRule = '<p class="lead small">At least 8 characters, with a capital letter, a small letter and a digit. It opens this document only.</p>'
const codeForm = (c, err = '', cls = '') => `<div class="form"><p class="lead small">For the first time you open a document you were invited to. From then on you use your password.</p>${field('Document', 'Thesis')}${field('Your name', 'Ben')}${field('One-time code', `<span class="mono">${c}</span>`, cls)}${err ? `<p class="error">${err}</p>` : ''}${field('Choose a password', `<span>••••••••••</span>${eye}`)}${pwRule}${buttons(btn('Open', 'primary'), btn('Back'))}</div>`
const benSide = sidebar('Ben’s laptop', '192.168.1.23', srv('on', 'Ana’s laptop', 'online', pen))
const benList = `<div class="list"><h3>On Ben’s laptop · 2</h3>${doc('text', 'Thesis', 'Text · from Ana’s laptop · just now', true)}${doc('table', 'Household 2026', 'Table · 3 days ago')}</div>`
const small = (body) => `<div class="modal" style="width:350px">${body}</div>`
const first = [
  row(board('A · Ben has the document and a code', 'A new link beside “I forgot my password”, which already works this way.', front(benSide, `<h1>Ben’s laptop</h1><p class="sub">Tables, texts and slides on this place, and the documents you opened before.</p>${tools('Ben’s laptop')}<div class="cols">${benList}${signIn('Thesis', 'Ben')}</div>`), 'wide'),
    board('B · With the code', 'Code and new password in one step, as with the recovery key. Open then shows the document.', small(codeForm('K7QM-4PXR')))),
  row(
    board('C · A typing mistake', 'Small letters and a missing dash are accepted.', small(codeForm('K7QM-4PXB', 'This isn’t the code for Ben. Check the code and the name.', 'bad'))),
    board('D · Already used', 'If it wasn’t Ben, someone else has got in: so it says what to do.', small(codeForm('K7QM-4PXR', 'This code has already been used. If that wasn’t you, tell the person who invited you.', 'bad'))),
    board('E · Replaced by a new one', 'Only once this device has heard of the new code.', small(codeForm('K7QM-4PXR', 'This code has been replaced by a newer one. Ask for the new code.', 'bad'))),
  ),
  row(
    board('F · The code was used twice', 'Ben had come in and was writing. Over the whole window, as when a file is lost (task #1213).', overWindow('Your code was used twice', ['Your code for “Thesis” was used on two devices, so claudia let neither in. You can’t type any further.', 'What you wrote doesn’t reach the others. Copy the text from here, then ask Ana for a new code.'], btn('Copy the text') + btn('Back to the documents', 'primary')), 'wide'),
    board('G · Someone else has it open on this computer', 'On Ana’s laptop, where Ana has opened “Thesis” since claudia was started. With “Lock” (#1227), the second sentence changes.', small(signIn('Thesis', 'Ben').replace('<div class="buttons">', '<p class="error">Ana has opened “Thesis” on this computer. To open it as someone else, start claudia again.</p><div class="buttons">'))),
  ),
]

// --- 3 Send ----------------------------------------------------------------------------------------------------------
const opt = (on, name, sub, state) => `<div class="opt ${on ? 'on' : ''}"><span class="radio"></span><span class="t">${name}<small>${sub}</small></span>${state}</div>`
const online = '<span class="st"><span class="d on"></span>online</span>'
const offline = '<span class="st"><span class="d off"></span>not online</span>'
const thesis = `<div class="buttons">${app('text', 26)}<span><b style="font-weight:500">Thesis</b><br><span class="lead small">Text, with its whole history and chat</span></span></div>`
const known = (sel) => `<div class="pick">${opt(sel === 0, 'Ben’s laptop', '192.168.1.23', online)}${opt(false, 'Studio PC', 'last seen yesterday', offline)}${opt(sel === 2, 'Another device', 'by its address', '')}</div>`
const address = (v) => `${field('Address', `<span class="mono">${v}</span>`, 'focus')}<p class="lead small">The other person finds it on the front page of their claudia, under This place.</p>`
const send = [
  row(
    board('A · The first time: an address', 'File ▸ Manage ▸ Send Document… With no places yet, only the address is asked.', modal('Send document', `${thesis}${address('192.168.1.23')}${buttons(btn('Send', 'primary'), btn('Cancel'))}`)),
    board('B · Known places', 'Places first; Another device opens the address field of A.', modal('Send document', `${thesis}<div class="sec"><h3>To</h3>${known(0)}</div>${buttons(btn('Send', 'primary'), btn('Cancel'))}`)),
    board('C · Straight from inviting (#1218)', 'The code is shown only once, so it stays in sight here.', modal('Send document', `${thesis}<div class="box info" style="align-items:center;justify-content:space-between"><span>Ben’s code: <b class="mono" style="font-weight:500">K7QM-4PXR</b><br><span class="lead">Tell Ben yourself; it isn’t sent along.</span></span>${btn('Copy', 'small')}</div><div class="sec"><h3>To</h3>${known(0)}</div>${buttons(btn('Send', 'primary'), btn('Not now'))}`)),
  ),
  row(
    board('D · Nobody is invited yet', 'A hint, not a barrier: it may be her own second device.', modal('Send document', `${thesis}${box('warn', 'Only you can open “Thesis” so far. To let someone else open it, invite them first. <span class="link">Share…</span>')}${address('192.168.1.23')}${buttons(btn('Send', 'primary'), btn('Cancel'))}`)),
    board('E · Waiting for the answer', 'The name comes from the device that answered at the address.', modal('Send document', `${thesis}<div class="buttons"><span class="spin"></span><span>Waiting for <b style="font-weight:500">Ben’s laptop</b> to accept…</span></div><p class="lead">You can close this window and go on writing. claudia tells you the answer.</p>${buttons(btn('Close', 'primary'), btn('Don’t send'))}`)),
    board('F · Accepted', 'In this window, or as a notice if it is closed.', modal('Send document', `${thesis}${box('ok', '<b style="font-weight:500">Ben’s laptop has accepted “Thesis”.</b><br>It is now one of your places. When both of you are online, changes reach each other by themselves.')}${buttons(btn('Done', 'primary'))}`)),
  ),
  row(
    board('G · Declined', '', modal('Send document', `${thesis}${box('err', '<b style="font-weight:500">Ben’s laptop has declined “Thesis”.</b><br>Nothing was sent.')}${buttons(btn('Close', 'primary'), btn('Send again'))}`)),
    board('H · Can’t be reached', 'Nothing is kept waiting: Ana sends again later.', modal('Send document', `${thesis}${field('Address', '<span class="mono">192.168.1.23</span>', 'bad')}${box('err', '<b style="font-weight:500">No claudia can be reached at 192.168.1.23.</b><br>Check the address, that claudia is running there, and that both devices are on the same network.')}${buttons(btn('Try again', 'primary'), btn('Cancel'))}`)),
    board('I · A different device answers', 'For a known place only. The button opens the window of mock 5, C.', modal('Send document', `${thesis}${box('err', '<b style="font-weight:500">This isn’t the Ben’s laptop you know.</b><br>A different device, “Office PC”, answers at 192.168.1.23. Nothing was sent. Ask Ben for the address of the laptop.')}${buttons(btn('Change the address…', 'primary'), btn('Cancel'))}`)),
  ),
]

// --- 4 Incoming ------------------------------------------------------------------------------------------------------
const incoming = (name, kind, isNew, cls = '') => `<div class="toast ${cls}"><div class="h">${app(kind, 28)}<span><b style="font-weight:600">Ana’s laptop</b> wants to send you <b style="font-weight:600">${name}</b></span></div><p class="lead small">${kind === 'text' ? 'Text' : 'Table'} · 240 KB · from 192.168.1.10</p>${isNew ? '<p class="small">You don’t know this device yet. If you accept, it becomes one of your places, and your laptop one of its places.</p>' : ''}${buttons(btn('Accept', 'primary'), btn('Decline'))}</div>`
const win = (toast) => `<div class="win"><div class="top">${app('text')}<b style="font-weight:500">Letter to the landlord</b><span class="menu"><span>File</span><span>Edit</span><span>View</span><span>Insert</span><span>Format</span><span>Tools</span><span>Help</span></span><span class="lead">Ben</span></div><div class="paper"><h4>Letter to the landlord</h4>Dear Ms Weber,<br>the heating in the kitchen has been cold since Monday. Could you please send someone to look at it this week?</div>${toast}</div>`
const inc = [
  row(board('A · Ben is writing when it arrives', 'A notice in the corner of every claudia window. It takes no focus and covers no text being typed; the answer in one window clears it in all.', win(incoming('Thesis', 'text', true)), 'wide')),
  row(board('B · Ben is on the front page', 'The same notice, on top of the list.', front(sidebar('Ben’s laptop', '192.168.1.23', ''), `${incoming('Thesis', 'text', true, 'full')}<h1>Ben’s laptop</h1><p class="sub">Tables, texts and slides on this place, and the documents you opened before.</p>${tools('Ben’s laptop')}<div class="cols"><div class="list"><h3>On Ben’s laptop · 1</h3>${doc('table', 'Household 2026', 'Table · 3 days ago')}</div>${signIn('', '')}</div>`), 'wide')),
  row(
    board('C · A place Ben knows', 'A new document always asks, but without the sentence on places.', incoming('Budget', 'table', false)),
    board('D · Accepted', 'Open… goes to the front page, with “Thesis” chosen, for name and code (mock 2).', `<div class="toast"><div class="h">${app('text', 28)}<span><b style="font-weight:600">Thesis</b> is on your laptop now.</span></div><p class="lead small">In your working folder, from Ana’s laptop. To open it the first time you need the code Ana tells you.</p>${buttons(btn('Open…', 'primary'), btn('Later'))}</div>`),
    board('E · Ana took it back, or went offline', 'Instead of the request, if Ben hadn’t answered yet.', `<div class="toast"><div class="h">${app('text', 28)}<span>Ana’s laptop is no longer sending <b style="font-weight:600">Thesis</b>.</span></div>${buttons(btn('Close'))}</div>`),
  ),
]

// --- 5 Places --------------------------------------------------------------------------------------------------------
const connect = btn('Connect', 'small')
const others = (cur) => srv('on', 'Ben’s laptop', 'online', pen, cur) + srv('off', 'Studio PC', 'not online', connect + pen)
const alone = (body) => `<div class="side alone"><p class="st-title">Other places</p>${body}</div>`
const places = [
  row(board('A · Ana’s front page', 'This place, with the address to pass on, then the devices hers has met. “+ Connect to a server…” is gone: a place appears when a document is accepted.', front(sidebar('Ana’s laptop', '192.168.1.10', others()), `<h1>Ana’s laptop</h1><p class="sub">Tables, texts and slides on this place, and the documents you opened before.</p>${tools('Ana’s laptop')}<div class="cols"><div class="list"><h3>On Ana’s laptop · 3</h3>${doc('text', 'Thesis', 'Text · 2 min ago', true)}${doc('table', 'Budget', 'Table · yesterday')}${doc('text', 'Diary', 'Text · 4 days ago')}</div>${signIn('Thesis', 'Ana')}</div>`), 'wide')),
  row(board('B · Ana has clicked Ben’s laptop', 'Only the documents both have. What else Ben has is not shown, and Ben doesn’t see “Diary”.', front(sidebar('Ana’s laptop', '192.168.1.10', others(true), false), `<h1>Ben’s laptop</h1><p class="sub"><span class="st" style="font-size:14px"><span class="d on"></span>Online · 192.168.1.23</span></p>${tools('Ben’s laptop')}<div class="cols"><div class="list"><h3>On both · 2</h3>${doc('text', 'Thesis', 'Text · 2 min ago', true)}${doc('table', 'Budget', 'Table · yesterday')}<p class="lead small" style="margin-top:6px">Changes reach each other by themselves while both places are online. To send another document, open it and choose File ▸ Manage ▸ Send Document…</p></div>${signIn('Thesis', 'Ana')}</div>`), 'wide')),
  row(
    board('C · The pencil: name and address', 'Opens a small window. An address where nothing answers is saved too; claudia keeps trying it.', modal('Ben’s laptop', `${field('Name', 'Ben at home', 'focus')}<p class="lead small">Only you see this name.</p>${field('Address', '<span class="mono">192.168.1.57</span>')}<p class="lead small">If the address has changed, ask Ben: it is on the front page of his claudia, under This place.</p>${buttons(btn('Save', 'primary'), btn('Cancel'))}<div class="sec line">${buttons(btn('Remove this place…'))}</div>`)),
    board('D · The new address belongs to another device', 'After Save. claudia knows the device itself, not only its address, so a wrong address can’t swap one for another.', modal('Ben’s laptop', `${field('Name', 'Ben at home')}${field('Address', '<span class="mono">192.168.1.75</span>', 'bad')}<p class="error">A different device, “Office PC”, answers at 192.168.1.75. The address wasn’t changed.</p>${buttons(btn('Save', 'primary'), btn('Cancel'))}<div class="sec line">${buttons(btn('Remove this place…'))}</div>`)),
    board('E · Removing a place', 'Asks first, as it says what stays. Ben isn’t told; on his laptop, Ana’s stays in the list as not online.', modal('Remove Ben’s laptop?', `<p>It goes from your places, and your laptop no longer connects to it.</p><p>The documents you both have stay on both devices, but changes no longer pass between the two. Ben can still open his copies.</p><p class="lead">It becomes a place again when one of you sends the other a document and it is accepted.</p>${buttons(btn('Cancel'), btn('Remove', 'primary'))}`)),
  ),
  row(
    board('F · After pressing Connect', '', alone(srv('on', 'Ben’s laptop', 'online', pen) + srv('off', 'Studio PC', 'connecting…', '<span class="spin"></span>'))),
    board('G · Not reached', 'claudia keeps trying by itself.', alone(srv('on', 'Ben’s laptop', 'online', pen) + srv('off', 'Studio PC', 'not reached', connect + pen))),
    board('H · A different device answers', 'Nothing is sent to it. The link opens window C.', alone(srv('alert', 'Ben’s laptop', 'a different device answers', pen) + '<p class="error" style="padding:0 9px 8px 27px;font-size:12px">“Office PC” answers at 192.168.1.23. Nothing is sent to it. <span class="link" style="font-size:12px">Change the address…</span></p>' + srv('off', 'Studio PC', 'not online', connect + pen))),
  ),
  row(
    board('I · Without a network', 'In place of the address. It comes back by itself once there is a network.', `<div class="side alone"><p class="st-title">This place</p>${srv('off', 'Ana’s laptop', 'no network', pen)}<p style="padding:2px 9px 0 27px;font-size:11.5px;color:var(--muted)">Other devices can’t reach this one right now. Its address appears here once it is connected to a network.</p><p class="st-title next">Other places</p>${srv('off', 'Ben’s laptop', 'not online', connect + pen)}</div>`),
  ),
]

const list = [
  ['1-share', 'Mock 1 · Share, with a one-time code', 'Ana’s device · tasks #1214, #1215, #1218 · the recovery key, changing a role and Remove come with E18.9', share],
  ['2-first-opening', 'Mock 2 · Ben opens the document for the first time', 'Ben’s device · tasks #1214, #1215 · “I forgot my password” comes with E18.9 · on the front page, “Mine” and “Or start a new one” stay as they are and are left out here', first],
  ['3-send-document', 'Mock 3 · Send Document…', 'Ana’s device · tasks #1216, #1218', send],
  ['4-incoming-document', 'Mock 4 · A document arrives', 'Ben’s device · task #1216 · on the front page, “Mine” and “Or start a new one” stay as they are and are left out here', inc],
  ['5-places', 'Mock 5 · Places on the front page', 'Ana’s device · tasks #1217, #1216 · “Mine” and “Or start a new one” stay as they are and are left out here', places],
]

/** A mock as a page that loads in a browser from a file: { name, title, html }. */
export const sheet = ([name, title, about, rows], more = '') => ({
  name,
  title,
  html: `<!doctype html><html lang="en"><meta charset="utf-8">${fonts}<style>${style}${more}</style><body><div class="sheet"><h1>${title}</h1><p class="about">${about}</p>${rows.join('')}</div></body></html>`,
})

export const mocks = list.map((mock) => sheet(mock))

// What the mocks of E18.9 are drawn with too (doc/notes/mockups/e18-9/mocks.mjs).
export { app, ana, board, box, btn, buttons, code, doc, eye, field, front, invite, modal, overWindow, pwRule, row, select, sidebar, small, srv, tools }
