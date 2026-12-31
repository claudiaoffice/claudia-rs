import { describe, expect, it } from 'vitest'
import { alsoWroteNote, authorName, caretName, heldByWords, indicatorWords, pendingWordsFor, selectedByWords, lockWords, lostDeviceBar, myName, notConnectedBar, personName, stepNoteWords, textNoteWords } from '~/lib/protocol-4/window-words'

describe('the words of a composes window on a device', () => {
  it('says the scenarios\' sentences for the bar and the note', () => {
    expect(notConnectedBar()).toBe('Not connected to other devices: what you write is kept and shared when they are back')
    expect(alsoWroteNote({ branch: 'b7-12', name: 'Ben', own: false, together: false })).toBe(
      'Ben also wrote while you were apart, merging their work from their branch into yours becomes possible later',
    )
    expect(alsoWroteNote({ branch: 'a9-3', name: 'Ana', own: true, together: false })).toBe(
      'You also wrote on another device while you were apart, merging that work from its branch into yours becomes possible later',
    )
    expect(alsoWroteNote({ branch: '5eed-1', name: 'Ben', own: false, together: true })).toBe(
      'Ben also wrote in this document while you didn’t share it. Both texts are together in it now.',
    )
    expect(alsoWroteNote({ branch: '5eed-1', name: 'Ana', own: true, together: true })).toBe(
      'You also wrote in this document on another device while you didn’t share it. Both texts are together in it now.',
    )
    expect(lostDeviceBar()).toContain('your device was lost')
  })

  it('never shows a person as an empty line, as a device whose author has no name sends none', () => {
    expect(personName('Ben')).toBe('Ben')
    expect(personName('')).toBe('Someone without a name')
    expect(authorName('Ben')).toBe('Ben')
    expect(authorName('')).toBe('Someone without a name')
    expect(authorName(null)).toBe('Someone on another device')
    expect(myName('Ana')).toBe('Ana (you)')
    expect(myName('')).toBe('You')
  })

  it('has the indicator say first how the window stands with its device, then the device with the others', () => {
    const told = (connected: boolean, apart = false) => ({ connected, apart, alsoWrote: [] })
    expect(indicatorWords('connecting', told(true))).toBe('Connecting to your device…')
    expect(indicatorWords('reconnecting', told(true))).toBe('Connecting to your device again…')
    expect(indicatorWords('closed', told(true))).toBe('Not connected to your device')
    expect(indicatorWords('open', told(true))).toBe('Connected to other devices')
    expect(indicatorWords('open', told(false, true))).toBe('Not connected to other devices')
    expect(indicatorWords('open', told(false))).toBe('Connected to your device')
  })

  it('says why typing was refused, in the scenarios\' words, and when the text was loaded again', () => {
    expect(textNoteWords({ kind: 'held', user: 'Ana', own: true })).toBe('You are typing here in another window')
    expect(textNoteWords({ kind: 'held', user: 'Ana', own: false })).toBe('Ana is typing here') // a peer of the same name
    expect(textNoteWords({ kind: 'held', user: 'Ben', own: false })).toBe('Ben is typing here')
    expect(textNoteWords({ kind: 'held', user: '', own: false })).toBe('Someone without a name is typing here')
    expect(textNoteWords({ kind: 'held', user: null, own: false })).toBe('Someone on another device is typing here')
    expect(textNoteWords({ kind: 'waits_for_keys' })).toContain('has to be online first')
    expect(textNoteWords({ kind: 'reloaded' })).toContain('loaded again')
    expect(textNoteWords({ kind: 'stuck' })).toContain('Reload the page')
    expect(textNoteWords({ kind: 'dropped' })).toContain('may be missing')
  })

  it('says whose caret and whose held words they are, one\'s own other window as "you, in another window"', () => {
    const ana = { kind: 'user' as const, user: 'Ana', color: '#e6194b' }
    const own = { kind: 'own' as const, color: '#e6194b' }
    expect(caretName(ana)).toBe('Ana')
    expect(caretName({ ...ana, user: '' })).toBe('Someone without a name')
    expect(caretName({ ...ana, user: null })).toBe('Someone on another device')
    expect(heldByWords({ ...ana, user: null })).toBe('Held by someone on another device')
    expect(selectedByWords(ana)).toBe('Selected by Ana')
    expect(pendingWordsFor(ana)).toBe("Waiting for Ana's words")
    expect(pendingWordsFor({ ...ana, user: null })).toBe('Waiting for words held on another device')
    expect(selectedByWords(own)).toBe('Selected by her in another window')
    expect(selectedByWords({ ...ana, user: null })).toBe('Selected by someone on another device')
    expect(caretName(own)).toBe('You, in another window')
    expect(heldByWords(ana)).toBe('Held by Ana')
    expect(heldByWords(own)).toBe('Held by her in another window')
  })

  it('says that a step waits, and that it went in, to both people', () => {
    expect(stepNoteWords({ kind: 'waiting', step: 's', user: 'Ben' })).toBe("Your words wait for Ben's")
    expect(stepNoteWords({ kind: 'waiting', step: 's', user: null })).toBe('Your words wait for words held on another device')
    expect(stepNoteWords({ kind: 'released', step: 's', user: 'Ben' })).toBe("Your words waited for Ben's and are in the text now")
    expect(stepNoteWords({ kind: 'released', step: 's', user: null })).toBe('Your words waited and are in the text now')
    expect(stepNoteWords({ kind: 'other_waited', step: 's', user: 'Ben' })).toBe("Ben's words waited for yours and are in the text now")
    expect(stepNoteWords({ kind: 'other_waited', step: 's', user: null })).toBe('Words from another device waited for yours and are in the text now')
  })

  it('lists a lock of one\'s own other window as one\'s own', () => {
    expect(lockWords({ user: 'Ben', own: false })).toBe('Ben has a lock on part of the text')
    expect(lockWords({ user: 'Ana', own: true })).toBe('You have a lock on part of the text in another window')
    expect(lockWords({ user: null, own: false })).toBe('Someone on another device has a lock on part of the text')
  })
})
