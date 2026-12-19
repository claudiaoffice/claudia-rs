---
id: D3132
title: "While an edit is on its way, the window keeps the text events that come and applies them with its answer"
status: current
applies-to: all
date: 2026-12-19
round: "E18.3 composes: text, the web's text view on protocol 4 (#1055)"
supersedes: []
superseded-by: []
---

# D3132 · While an edit is on its way, the window keeps the text events that come and applies them with its answer

While a `replace_text` of the window is on its way, every `text` and `named` event that comes is kept, in order. When
the answer comes, the window applies them all, then takes the edit out of its queue of edits not answered yet, in one
step with nothing drawn between. The ids of the characters the edit put in are read from the window text: the answer's
`cursor`, renamed by any `named` among the kept events, is the last of them, and the edit's text's length of characters
ending there are the others. If they are not there, or are not what the edit typed, the window is out of step and asks
for the text again (`paragraphs`). A refusal applies the kept events too, then takes the edit back.

While `paragraphs` is on its way, the window drops the `text` events that come, as the answer holds them, but asks
again if any came, a few times at most: on #1042's device the answer's version is read in a second turn of the
document host, and a text event sent in between would be on top of the answer.

**Notes.** *Why.* D3120 says an edit stays on its way until its answer, never until its event (the spike's first bug),
and #1053's note says `cause` covers everything a request changed in its window, a session it took the lock over from
included, so an event with the request's cause is not "its" insert. Matching by the answer needs neither: the window
never looks at `cause`, and the session layer keeps request ids to itself (#1048). The window never draws an edit twice
(once from its event, once from its queue), and never half applies one. Others' changes wait at most one local round
trip. The walk back from the cursor is checked against the text typed, so no id is predicted (D3120's first condition).

*Rejected.* Applying events at once and hiding the edit on its way once "its" insert came (the spike's `arrived`),
which matches by events. Exposing request ids from the session layer and holding back only events whose `cause` is the
edit's: more surface, the same result. Counting the edit's ids from the cursor's counter, which breaks when a session
ends between two of its characters.

*Cost.* A text event of someone else waits for the window's own answer. On one device that is a round trip within the
device.

*For the device.* Reading the text and its version in one turn of the document host would make the second paragraph's
retry unnecessary (a Taiga item for #1042's module).

*Second opinion (Fable).* Agreed: the only choice that needs no request id and matches by the answer. It found the gap
in `paragraphs` (the second turn) and asked for the check of the walk against the text typed; both are in.

Agreed by the owner on 2026-12-19, as written (decisions review).
