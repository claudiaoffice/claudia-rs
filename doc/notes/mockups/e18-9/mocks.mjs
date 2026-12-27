// The mocks of E18.9 (Taiga #994), drawn with the parts of E18.14's (../e18-14/mocks.mjs). build.mjs makes the PNGs.
import { app, ana, board, box, btn, buttons, code, doc, eye, field, front, invite, modal, overWindow, pwRule, row, select, sheet, sidebar, small, tools } from '../e18-14/mocks.mjs'

const style = `
.key { display: grid; grid-template-columns: repeat(4, 1fr); gap: 6px 10px; padding: 14px 16px; border-radius: 12px; background: var(--mist); }
.key code { font: 500 15px/1.3 var(--font-mono); letter-spacing: .04em; }
.tick { display: flex; gap: 8px; align-items: center; } .tick i { width: 15px; height: 15px; border: 1.5px solid var(--line-field); border-radius: 4px; flex: none; }
.btn.off { opacity: .45; }
.pop { position: absolute; left: 118px; top: 38px; width: 236px; background: var(--surface); border: 1px solid var(--line-field); border-radius: 10px; box-shadow: var(--shadow); padding: 6px; font-size: 13px; }
.pop span { display: flex; justify-content: space-between; padding: 6px 10px; border-radius: 6px; } .pop span small { color: var(--muted); }
.pop .on { background: color-mix(in srgb, var(--iris) 12%, white); } .pop hr { border: 0; border-top: 1px solid var(--line); margin: 5px 4px; }
.band { display: flex; gap: 10px; align-items: center; padding: 9px 16px; font-size: 13px; background: color-mix(in srgb, var(--iris) 9%, white); border-bottom: 1px solid var(--line); } .band .t { flex: 1; }
.band.err { background: color-mix(in srgb, var(--rose) 11%, white); } .band.warn { background: color-mix(in srgb, var(--apricot) 20%, white); }
.win { position: relative; height: auto; } .win .paper { height: 190px; } .tall .paper { height: 330px; }
.main > .box { margin-bottom: 16px; }
`
const strong = (text) => `<b style="font-weight:500">${text}</b>`
const pw = (label, cls = '') => field(label, `<span>••••••••••</span>${eye}`, cls)
const key = `<div class="key">${'7KQ2 M4XR 9TNC VH3W B6PD 2ZQF K8JY R5AM X3TE 6WGN D9CS P4HV QM7B'.split(' ').map((g) => `<code>${g}</code>`).join('')}</div>`
const tick = (text) => `<div class="tick"><i></i>${text}</div>`
const sealed = box('info', 'This document is encrypted. Only the people listed here can read it, wherever a copy of the file ends up.')
const recovery = `<div class="sec line"><h3>Recovery key</h3><p class="lead small">If you forget your password, the recovery key lets you choose a new one.</p>${buttons(btn('Make a new recovery key…'))}</div>`
const people = (...others) => `<div class="sec"><h3>People in this document</h3><ul class="roster">${ana}${others.join('')}</ul></div>`
const person = (name, role, extra = '', sub = '') => `<li><span class="who">${name}${sub ? `<small>${sub}</small>` : ''}</span>${select(role)}${extra}${btn('Remove…', 'small')}</li>`
const words = 'Rivers carry more than water. Every flood leaves behind a layer that can be read like the page of a diary.'
const menu = '<span class="menu"><span>File</span><span>Edit</span><span>View</span><span>Insert</span><span>Format</span><span>Tools</span><span>Help</span></span>'
const win = (who, band = '', over = '') => `<div class="win"><div class="top">${app('text')}<b style="font-weight:500">Thesis</b>${menu}<span class="lead">${who}</span></div>${band}<div class="paper"><h4>Thesis</h4>${words}</div>${over}</div>`
const band = (kind, text, ways = '') => `<div class="band ${kind}"><span class="t">${text}</span>${ways}</div>`

// --- 1 The recovery key ----------------------------------------------------------------------------------------------
const recoveryKey = [
  row(
    board('A · Right after Create document', 'Before the document is shown. Can’t be closed without the tick. This window exists today; only the words change.', modal('Your recovery key', `<p class="lead">If you forget your password, this key is the only way back into <b style="color:var(--text)">Thesis</b>. claudia doesn’t keep it and will ${strong('never show it again')}: write it down or put it in your password manager, and keep it away from the document.</p>${key}${buttons(btn('Copy'))}${tick('I have stored the recovery key somewhere safe.')}${buttons(btn('Continue', 'primary off'))}`, 'w')),
    board('B · Share, once files are encrypted', 'The orange notice “isn’t encrypted yet” of E18.14 is replaced.', modal('Share this document', `${people(person('Ben', 'edit', btn('New code…', 'small')), person('Carla', 'only look', btn('New code…', 'small')))}${invite('Name', true)}${sealed}${recovery}`, 'w')),
    board('C · Making a new one', 'Asks first, because the old key goes. After it: the window of A, with “The key you had before no longer works.”', modal('Make a new recovery key?', `<p>The old key stops working. On a device that isn’t connected right now, it stops working once that device is connected again.</p><p class="lead">A copy of the file from before still opens with the old key.</p>${buttons(btn('Cancel'), btn('Make a new key', 'primary'))}`)),
  ),
]

// --- 2 Lock ----------------------------------------------------------------------------------------------------------
const entry = (label, chord = '', cls = '') => `<span class="${cls}">${label}<small>${chord}</small></span>`
const fileMenu = `<div class="pop">${entry('New…')}${entry('Open…')}<hr>${entry('Print…')}<hr>${entry('Manage', '▸')}<hr>${entry('Close', 'Ctrl+Alt+W')}${entry('Lock', '', 'on')}<hr>${entry('Quit', 'Ctrl+Q')}</div>`
const side = sidebar('Ana’s laptop', '192.168.1.10', '')
const head = `<h1>Ana’s laptop</h1><p class="sub">Tables, texts and slides on this place, and the documents you opened before.</p>${tools('Ana’s laptop')}`
const list = (meta) => `<div class="list"><h3>On Ana’s laptop · 2</h3>${doc('text', 'Thesis', meta, true)}${doc('table', 'Budget', 'Table · yesterday')}</div>`
const openNow = `<div class="form">${field('Document', 'Thesis')}${box('info', `${strong('Unlocked for Ana')}<br>Nobody needs a password here until claudia stops or you choose Lock.`)}${buttons(btn('Open', 'primary'), btn('Lock'))}</div>`
const signIn = (error) => `<div class="form">${field('Document', 'Thesis')}${field('Your name', 'Ben')}${pw('Password')}<p class="error">${error}</p>${buttons(btn('Open', 'primary'))}</div>`
const lock = [
  row(board('A · File ▸ Lock', 'Below Close. Close leaves the document unlocked, Lock doesn’t. It closes the document in every window of this device; what is being typed is finished first. Entries that don’t change are partly left out.', win('Ana', '', fileMenu), 'wide tall')),
  row(board('B · The document is unlocked', 'On the front page, after Close. It opens without a password, as claudia still has the keys. “Lock” is here too.', front(side, `${head}<div class="cols">${list('Text · unlocked · 2 min ago')}${openNow}</div>`), 'wide')),
  row(board('C · After Lock', 'Name and password are asked again. Changes still arrive while it is locked, and the list shows when.', front(side, `${box('ok', `${strong('“Thesis” is locked.')} Changes from the others still arrive. You see them when you unlock it.`)}${head}<div class="cols">${list('Text · changed just now')}<div class="form">${field('Document', 'Thesis')}${field('Your name', 'Ana')}${field('Password', `<span></span>${eye}`)}${buttons(btn('Open', 'primary'))}<p><span class="link">I have a one-time code</span></p><p><span class="link">I forgot my password</span></p></div></div>`), 'wide')),
  row(
    board('D · Someone else has unlocked it here', 'Replaces board G of mock 2 in E18.14, which told Ben to start claudia again.', small(signIn('Ana has unlocked “Thesis” on this computer. To open it as someone else, Ana chooses File ▸ Lock first.'))),
    board('E · A document from before', 'The file stays as it is.', small(signIn('“Thesis” was made by an older version of claudia, before documents were encrypted. This version can’t open it.'))),
  ),
]

// --- 3 Password ------------------------------------------------------------------------------------------------------
const forgot = (error = '', cls = '') => `<div class="form"><p class="lead small">The recovery key was shown to the owner when the document was made. With it, the owner chooses a new password.</p>${field('Document', 'Thesis')}${field('Your name', 'Ana')}${field('Recovery key', '<span class="mono">7KQ2-M4XR-9TNC-VH3W-…</span>', cls)}${error ? `<p class="error">${error}</p>` : ''}${pw('New password')}${pwRule}${buttons(btn('Get back in', 'primary'), btn('Back'))}<p class="lead small">You aren’t the owner? Ask the owner for a new one-time code.</p></div>`
const password = [
  row(
    board('A · File ▸ Manage ▸ Password…', 'As today, with one more sentence.', modal('Change your password', `<p class="lead">For <b style="color:var(--text)">Thesis</b>, as <b style="color:var(--text)">Ben</b>. Everybody else keeps their own password.</p>${pw('Current password')}${pw('New password')}<p class="lead small">At least 8 characters, with a capital letter, a small letter and a digit.</p>${box('info', 'Copies of the file from before still open with the old password.')}${buttons(btn('Change password', 'primary'), btn('Cancel'))}`)),
    board('B · Changed, and Ana’s claudia knows', 'Also what Ana sees at once when she changes her own.', modal('Your password is changed', `<p>From now on “Thesis” opens with your new password, on all your devices.</p>${buttons(btn('Done', 'primary'))}`)),
    board('C · Changed, but Ana is offline', 'Until an owner’s claudia has confirmed it, the old password can still be used elsewhere.', modal('Your password is changed', `<p>On this device, “Thesis” opens with your new password.</p>${box('warn', 'The old one stops working for good once Ana’s claudia has heard of it. Until then, let your other devices connect: what you wrote there and hasn’t arrived by then doesn’t reach the others.')}${buttons(btn('Done', 'primary'))}`)),
  ),
  row(
    board('D · “I forgot my password”', 'This form exists today. New: it is for the owner, and says where everyone else gets help.', small(forgot())),
    board('E · A wrong key', 'A replaced key gives the same answer.', small(forgot('This isn’t the recovery key of “Thesis”, or it has been replaced by a newer one.', 'bad'))),
    board('F · Ben forgot his', 'In Ana’s Share window, “New code…” is there for everyone. Then the window with the code, as in E18.14.', modal('Make a new code for Ben?', `<p>With the code, Ben chooses a new password. His old one stops working.</p><p class="lead">He stays the same person in this document, and may do what he may do now. What he wrote on a device that hasn’t connected yet doesn’t reach the others.</p><p class="lead">Everyone in the document sees that he got a new code from you.</p>${buttons(btn('Cancel'), btn('Make a new code', 'primary'))}`)),
  ),
  row(
    board('G · Ben’s other device, still open with the old password', 'Over the whole window. If nothing was left out, the second sentence and “Copy the text” are missing.', overWindow('Your password was changed', ['Your password for “Thesis” was changed on another device. Open it again with the new one.', 'What you wrote here since 14:05 doesn’t reach the others. Copy it if you need it.'], btn('Copy the text') + btn('Open again', 'primary')), 'wide'),
    board('H · Changed twice', 'On two devices that hadn’t met. claudia can’t tell which one was Ben, so neither counts.', modal('Your password was not changed', `<p>Your password for “Thesis” was changed on two devices at once, so claudia kept the old one.</p><p class="lead">If you did only one of them, someone else knows your password: change it now, and tell Ana.</p>${buttons(btn('Change password…', 'primary'), btn('Later'))}`)),
  ),
]

// --- 4 Roles ---------------------------------------------------------------------------------------------------------
const roles = [
  row(
    board('A · Ana changes what Ben may do', 'The list in Share. From “only look” to “edit” happens at once; the other way asks first, B. Carla had forgotten her password: that she got a new code stays visible to everyone.', modal('Share this document', `${people(person('Ben', 'edit', btn('New code…', 'small')), person('Carla', 'only look', btn('New code…', 'small'), 'new code from Ana, Dec 27'))}${invite('Name', true)}`, 'w')),
    board('B · From “edit” to “only look”', '', modal('Change Ben to “only look”?', `<p>Ben still sees the text and what changes in it. He can no longer write, and gets nothing new of the history or the chat.</p><p>He keeps what he has already received. What he wrote and this device hasn’t received yet doesn’t reach anyone.</p>${buttons(btn('Cancel'), btn('Change to only look', 'primary'))}`)),
    board('C · Removing Ben', '', modal('Remove Ben from “Thesis”?', `<p>Ben can’t read anything written from now on. He keeps his copy as it is and can go on writing in it, but it no longer syncs with yours.</p><p>What he wrote and this device hasn’t received yet doesn’t reach anyone.</p>${buttons(btn('Cancel'), btn('Remove Ben', 'primary'))}`)),
  ),
  row(
    board('D · Ben is told that he was removed', 'In his window, once his device has heard of it. The text stays, and he goes on in his copy. With no other people in it, the copy is his alone.', win('Ben', band('err', `${strong('Ana has removed you from “Thesis”.')} You keep this copy and can go on writing in it. It no longer syncs with the others.`, btn('OK', 'small'))), 'wide'),
  ),
  row(
    board('E · Ben may only look now', 'In his window, at once. The history and the chat are no longer shown. “Copy the text” is there only if something of his was left out.', win('Ben · only look', band('warn', `${strong('Ana has changed what you may do: you can only look at “Thesis” now.')} What you wrote since 14:05 doesn’t reach the others.`, btn('Copy the text', 'small') + btn('OK', 'small'))), 'wide'),
  ),
  row(
    board('F · Ben may write again', 'What is missing of the history arrives on his device, then he can type.', win('Ben', band('', `${strong('You can edit “Thesis” now.')}`, btn('OK', 'small'))), 'wide'),
  ),
]

// --- 5 Only look -----------------------------------------------------------------------------------------------------
const look = [
  row(board('A · Carla reads along', 'Her device has only the text as it is now. Changes come about ten seconds later than for an editor. No history, no chat, no names of who wrote what.', win('Carla · only look', band('', 'You can only look at this document. Changes appear a few seconds after they are written.')), 'wide')),
  row(board('B · Nobody is there who can send her the text', 'No owner or editor is online with “Thesis” unlocked. She sees the last text she got.', win('Carla · only look', band('', `${strong('This is the text of today, 14:32.')} Newer changes appear when an owner or editor has the document open and is connected.`)), 'wide')),
  row(
    board('C · The first time, before any text has come', 'Possible when a file was made for her while nobody could make the text ready.', small(`<h2 style="font:400 22px/1.2 var(--font-display)">Thesis</h2><p>The text hasn’t arrived yet. It comes as soon as an owner or editor has the document open and is connected to this device.</p>${buttons(btn('Back to the documents', 'primary'))}`)),
    board('D · A text that wasn’t true', 'On an editor’s device, when what the viewers were shown differs from the document. claudia has already put the right text in its place.', `<div class="toast"><div class="h">${app('text', 28)}<span>People who may only look were shown a wrong text of <b style="font-weight:600">Thesis</b>.</span></div><p class="lead small">It was made on Ben’s device. claudia has replaced it with the right one. Ask Ben about it.</p>${buttons(btn('OK', 'primary'))}</div>`),
  ),
]

export const mocks = [
  ['1-recovery-key', 'Mock 1 · The recovery key', 'Ana’s device · tasks #1226, #1228', recoveryKey],
  ['2-lock', 'Mock 2 · Unlock once, and Lock', 'Ana’s device · tasks #1227, #1226 · on the front page, “Mine” and “Or start a new one” stay as they are and are left out here', lock],
  ['3-password', 'Mock 3 · Changing and forgetting a password', 'Task #1228', password],
  ['4-roles', 'Mock 4 · Changing what Ben may do, and removing him', 'Task #1231', roles],
  ['5-only-look', 'Mock 5 · Only the current text', 'Carla’s device · task #1230', look],
].map((mock) => sheet(mock, style))
