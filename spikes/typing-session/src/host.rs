//! The document host of the spike: one replica, one text, one window, and the window's typing run through the
//! kernel's lock session with provisional ids (the recommendation of D3120).
//!
//! The kernel's `Session` keeps its new characters as `Slot::New(char)`, without any name. The recommendation gives
//! each one a local number in the order typed, inside the kernel. The spike may not change `crates/`, so it keeps a
//! mirror of the session's slots here (`Live::slots`) that does the same as `session.rs` does, step for step. Session
//! undo would bring back an earlier copy of the slots and the mirror would not follow: the spike leaves undo out.

use std::collections::HashMap;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, OpeningId, PARAGRAPH_BREAK, Primitive, Primitives, Replica,
    Sequence, Session,
};
use serde_json::{Value, json};

/// A character as a window names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Char {
    /// A character of the history, by its dot.
    Real(Dot),
    /// A character typed in session `session`: the `local`-th typed in it.
    New { session: u32, local: u32 },
}

/// One place in the live session's locked text, as `session.rs` keeps it, with a name for the new ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Kept { id: Dot, removed: bool },
    New(u32),
}

impl Slot {
    fn is_visible(self) -> bool {
        !matches!(self, Slot::Kept { removed: true, .. })
    }
}

/// The live session and what the host keeps beside it.
struct Live {
    session: Session,
    number: u32,
    /// The character before the stretch.
    left: Option<Dot>,
    slots: Vec<Slot>,
    /// Each new character by its local number, to check the ids at the release.
    typed: HashMap<u32, char>,
    next_local: u32,
}

impl Live {
    fn char_of(&self, slot: Slot) -> Char {
        match slot {
            Slot::Kept { id, .. } => Char::Real(id),
            Slot::New(local) => Char::New {
                session: self.number,
                local,
            },
        }
    }

    /// How many visible characters come before `c`, if `c` is a visible character of the locked text.
    fn visible_index(&self, c: Char) -> Option<usize> {
        let mut seen = 0;
        for &slot in &self.slots {
            if !slot.is_visible() {
                continue;
            }
            if self.char_of(slot) == c {
                return Some(seen);
            }
            seen += 1;
        }
        None
    }

    /// The cursor (visible characters before it) for typing right after `after`, if that is in the locked text or
    /// is the character before it.
    fn cursor_after(&self, after: Option<Char>) -> Option<usize> {
        if after == self.left.map(Char::Real) {
            return Some(0);
        }
        self.visible_index(after?).map(|index| index + 1)
    }

    /// The character the cursor is after: the visible one before it, or the character before the stretch.
    fn before_cursor(&self) -> Option<Char> {
        match self.session.cursor().checked_sub(1) {
            None => self.left.map(Char::Real),
            Some(before) => self.slots.iter().filter(|slot| slot.is_visible()).nth(before).map(|&slot| self.char_of(slot)),
        }
    }

    /// The index of the visible slot number `visible`, or the end: as `Session::slot_index`.
    fn slot_index(&self, visible: usize) -> usize {
        self.slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.is_visible())
            .nth(visible)
            .map_or(self.slots.len(), |(index, _)| index)
    }

    fn visible(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_visible()).count()
    }
}

/// What the window asks to type: `text` after `after`, once `remove` is gone.
struct Edit {
    after: Option<Char>,
    remove: Option<(Char, Char)>,
    text: String,
}

/// The document host: the replica, the live session, and the provisional ids of the sessions that ended.
pub struct Host {
    replica: Replica,
    key: Key,
    author: AuthorId,
    live: Option<Live>,
    sessions: u32,
    /// Provisional ids of ended sessions, still resolved for requests that were on their way at the release.
    named: HashMap<(u32, u32), Dot>,
    idle: u64,
    longest: u64,
    radius: usize,
}

impl Host {
    pub fn new(idle: u64, longest: u64, radius: usize) -> Self {
        let mut replica = Replica::new(OpeningId::from_random(0x5eed_a11a_0000_0001));
        let key = Key::of_document("body");
        let author = AuthorId(1);
        // What a new compose holds is the domain's: here its first paragraph break and two words to type after.
        let creating = Primitives(vec![Primitive::Insert {
            sequence: key.clone(),
            after: None,
            text: format!("{PARAGRAPH_BREAK}Hi "),
        }]);
        replica
            .create(author, 0, creating, &AllowAll)
            .expect("an empty replica creates a document");
        Self {
            replica,
            key,
            author,
            live: None,
            sessions: 0,
            named: HashMap::new(),
            idle,
            longest,
            radius,
        }
    }

    fn sequence(&self) -> Sequence<char> {
        self.replica.content().text(&self.key).cloned().unwrap_or_default()
    }

    /// A window connects: whatever session was live ends, and it gets the text as runs.
    pub fn connect(&mut self, now: u64, latency: u64) -> Vec<Value> {
        let mut out = self.end(now, "a window connected");
        out.push(json!({ "event": "welcome", "data": { "idle_ms": self.idle, "longest_ms": self.longest, "radius": self.radius, "latency_ms": latency } }));
        out.push(json!({ "event": "snapshot", "data": { "runs": runs(&self.sequence()) } }));
        out.push(self.others());
        out
    }

    /// The window closed: its session ends, as no window is left to type in it.
    pub fn disconnect(&mut self, now: u64) {
        drop(self.end(now, "the window closed"));
    }

    /// Ends the live session when it is over (D3028): idle, or the longest time.
    pub fn tick(&mut self, now: u64) -> Vec<Value> {
        let Some(live) = &self.live else { return Vec::new() };
        if !live.session.is_over(now, self.idle, self.longest) {
            return Vec::new();
        }
        if live.session.is_over(now, self.idle, u64::MAX) {
            return self.end(now, "idle");
        }
        // The longest time: the session is handed straight over to a new one at the caret (D3028), while the person
        // types on. The kernel's `end_session` releases before the new claim; on one device nothing can come between,
        // but between devices the hand-over must claim again before it releases (D3120, Q6).
        let caret = live.before_cursor();
        let mut out = self.end(now, "the longest time");
        if let Ok(after) = caret.map(|c| self.resolve(c)).transpose()
            && let Ok(begun) = self.begin(now, &Edit { after, remove: None, text: String::new() })
        {
            out.extend(begun);
            out.push(self.others());
        }
        out
    }

    /// One request of the window: its events, then its answer, in the order they go out.
    pub fn request(&mut self, now: u64, message: &Value) -> Vec<Value> {
        let id = message["id"].clone();
        let params = &message["params"];
        let result = match message["method"].as_str() {
            Some("replace_text") => self.replace_text(now, params),
            Some("look") => self.look(now, params),
            _ => Err((Vec::new(), "unknown method".to_owned())),
        };
        match result {
            Ok((mut out, answer)) => {
                out.push(json!({ "id": id, "result": answer }));
                out
            }
            Err((mut out, message)) => {
                out.push(json!({ "event": "log", "data": format!("refused: {message}") }));
                out.push(json!({ "id": id, "error": { "code": "not_found", "message": message } }));
                out
            }
        }
    }

    /// `look { at }`: the caret is after `at`. Leaving the locked text ends the session, so the lock moves with the
    /// caret (D3028); the next keystroke claims the new place.
    fn look(&mut self, now: u64, params: &Value) -> Result<(Vec<Value>, Value), (Vec<Value>, String)> {
        let at = self.anchor(&params["at"]).map_err(|e| (Vec::new(), e))?;
        let inside = self.live.as_ref().is_some_and(|live| live.cursor_after(at).is_some());
        let out = if self.live.is_some() && !inside { self.end(now, "the caret left the locked text") } else { Vec::new() };
        Ok((out, json!({})))
    }

    /// `replace_text { after, remove?, text }` (protocol 4, 3f), in the live session or a new one.
    fn replace_text(&mut self, now: u64, params: &Value) -> Result<(Vec<Value>, Value), (Vec<Value>, String)> {
        let mut out = Vec::new();
        let edit = self.edit(params).map_err(|e| (Vec::new(), e))?;
        // Provisional ids of a session that ended (a release, a hand-over) are real ones by now.
        let edit = self.resolved(edit).map_err(|e| (Vec::new(), e))?;
        // A paragraph break is never typed into a session (D3121): Enter is a step of its own.
        let enter = edit.text.contains(PARAGRAPH_BREAK);
        if let Some(live) = &self.live
            && (enter || !covers(live, &edit))
        {
            let why = if enter { "a paragraph break" } else { "the edit reaches outside the locked text" };
            out.extend(self.end(now, why));
        }
        // After an ending, provisional ids of that session are real ones now.
        let edit = self.resolved(edit).map_err(|e| (out.clone(), e))?;
        if self.live.is_none() && (enter || self.removes_a_break(&edit)) {
            return self.own_step(now, &edit, out);
        }
        if self.live.is_none() {
            out.extend(self.begin(now, &edit).map_err(|e| (out.clone(), e))?);
        }
        let live = self.live.as_mut().expect("a session is live");
        if let Some((from, to)) = edit.remove {
            let (Some(first), Some(last)) = (live.visible_index(from), live.visible_index(to)) else {
                return Err((out, "the span is not in the locked text".to_owned()));
            };
            for _ in first..=last {
                live.session.move_to(first);
                live.session.delete_forward(now);
                let index = live.slot_index(first);
                match live.slots[index] {
                    Slot::New(_) => {
                        live.slots.remove(index);
                    }
                    Slot::Kept { id, .. } => live.slots[index] = Slot::Kept { id, removed: true },
                }
            }
            out.push(json!({ "event": "text", "data": { "op": "delete", "spans": [{ "from": wire(from), "to": wire(to) }] } }));
        }
        let mut cursor = edit.after;
        if !edit.text.is_empty() {
            let at = live.cursor_after(edit.after).ok_or_else(|| (out.clone(), "the place is not in the locked text".to_owned()))?;
            live.session.move_to(at);
            live.session.type_text(&edit.text, now);
            let first = live.next_local;
            for (offset, character) in edit.text.chars().enumerate() {
                let local = live.next_local;
                live.next_local += 1;
                let index = live.slot_index(at + offset);
                live.slots.insert(index, Slot::New(local));
                live.typed.insert(local, character);
            }
            let run = provisional_run(live.number);
            out.push(json!({ "event": "text", "data": { "op": "insert", "after": edit.after.map(wire),
                "run": { "run": run, "start": first, "text": edit.text } } }));
            cursor = Some(Char::New { session: live.number, local: live.next_local - 1 });
            debug_assert_eq!(live.session.cursor(), at + edit.text.chars().count());
        }
        debug_assert_eq!(live.session.preview().chars().count(), live.visible());
        // Saved before it is answered: a letter the window has an answer for survives a kill (D3120, Q19).
        let _ = self.replica.save_session(&self.live.as_ref().expect("live").session);
        out.push(self.others());
        Ok((out, json!({ "version": self.replica.history().steps().len().to_string(), "waiting": false, "cursor": cursor.map(wire) })))
    }

    /// Whether the span `edit` removes holds a paragraph break; its ends are real ids by now.
    fn removes_a_break(&self, edit: &Edit) -> bool {
        let Some((Char::Real(from), Char::Real(to))) = edit.remove else { return false };
        let sequence = self.sequence();
        let (Some(first), Some(last)) = (sequence.position_of(from), sequence.position_of(to)) else { return false };
        sequence.text().chars().skip(first).take(last + 1 - first).any(|c| c == PARAGRAPH_BREAK)
    }

    /// An edit that adds or removes a paragraph break, made as one step of its own once no session is live (D3121):
    /// Enter anywhere, Backspace at a paragraph's start, Delete at its end, a selection across a break. In the kernel
    /// it is checked for held parts where it is made (D3065); here nothing else holds anything.
    fn own_step(&mut self, now: u64, edit: &Edit, mut out: Vec<Value>) -> Result<(Vec<Value>, Value), (Vec<Value>, String)> {
        let real = |c: Char| match c {
            Char::Real(dot) => Ok(dot),
            Char::New { .. } => Err(format!("{} has no id yet", show(c))),
        };
        let after = match edit.after {
            None => None,
            Some(c) => Some(real(c).map_err(|e| (out.clone(), e))?),
        };
        let mut primitives = Vec::new();
        if let Some((from, to)) = edit.remove {
            let sequence = self.sequence();
            let (from, to) = (real(from).map_err(|e| (out.clone(), e))?, real(to).map_err(|e| (out.clone(), e))?);
            let (Some(first), Some(last)) = (sequence.position_of(from), sequence.position_of(to)) else {
                return Err((out, "no such characters".to_owned()));
            };
            let mut ranges: Vec<DotRange> = Vec::new();
            for dot in (first..=last).filter_map(|position| sequence.id_at(position)) {
                match ranges.last_mut() {
                    Some(range) if range.opening == dot.opening && range.last + 1 == dot.counter => range.last = dot.counter,
                    _ => ranges.push(DotRange::of(dot)),
                }
            }
            primitives.push(Primitive::Delete { sequence: self.key.clone(), ranges });
            out.push(json!({ "event": "text", "data": { "op": "delete", "spans": [{ "from": wire(Char::Real(from)), "to": wire(Char::Real(to)) }] } }));
        }
        if !edit.text.is_empty() {
            primitives.push(Primitive::Insert { sequence: self.key.clone(), after, text: edit.text.clone() });
        }
        let step = self
            .replica
            .make(self.author, now, Primitives(primitives), &AllowAll)
            .map_err(|error| (out.clone(), format!("refused: {error:?}")))?
            .clone();
        let mut cursor = after.map(Char::Real);
        if !edit.text.is_empty() {
            // The insert takes the step's id and the dots after it (`Primitive::Insert`).
            let (opening, start) = (step.id.opening, step.id.counter);
            out.push(json!({ "event": "text", "data": { "op": "insert", "after": cursor.map(wire),
                "run": { "run": opening_hex(opening), "start": start, "text": edit.text } } }));
            let last = start + edit.text.chars().count() as u64 - 1;
            cursor = Some(Char::Real(Dot { opening, counter: last }));
        }
        let what = match (edit.remove.is_some(), edit.text.is_empty()) {
            (true, true) => "a removal across a paragraph break".to_owned(),
            (true, false) => format!("a removal across a paragraph break, and {:?} put in", edit.text.replace(PARAGRAPH_BREAK, "¶")),
            (false, _) => format!("{:?} put in", edit.text.replace(PARAGRAPH_BREAK, "¶")),
        };
        out.push(json!({ "event": "log", "data": format!("a step of its own, no session: {what}") }));
        out.push(self.others());
        Ok((out, json!({ "version": self.replica.history().steps().len().to_string(), "waiting": false, "cursor": cursor.map(wire) })))
    }

    fn edit(&self, params: &Value) -> Result<Edit, String> {
        let after = self.anchor(&params["after"])?;
        let remove = match params.get("remove") {
            None | Some(Value::Null) => None,
            Some(span) => Some((parse(&span["from"])?, parse(&span["to"])?)),
        };
        let text = params["text"].as_str().unwrap_or_default().replace('\n', &PARAGRAPH_BREAK.to_string());
        Ok(Edit { after, remove, text })
    }

    fn anchor(&self, value: &Value) -> Result<Option<Char>, String> {
        if value.is_null() { Ok(None) } else { parse(value).map(Some) }
    }

    /// `edit` with every provisional id of an ended session turned into the real id it became.
    fn resolved(&self, edit: Edit) -> Result<Edit, String> {
        Ok(Edit {
            after: edit.after.map(|c| self.resolve(c)).transpose()?,
            remove: match edit.remove {
                Some((from, to)) => Some((self.resolve(from)?, self.resolve(to)?)),
                None => None,
            },
            text: edit.text,
        })
    }

    /// A provisional id of an ended session becomes the real id it got at the release; others stay as they are.
    fn resolve(&self, c: Char) -> Result<Char, String> {
        match c {
            Char::New { session, local } if self.live.as_ref().is_none_or(|live| live.number != session) => self
                .named
                .get(&(session, local))
                .map(|&dot| Char::Real(dot))
                .ok_or_else(|| format!("{} was typed and deleted again", show(c))),
            _ => Ok(c),
        }
    }

    /// Begins a session on `radius` words on each side of the edit (the stretch is the domain's choice).
    fn begin(&mut self, now: u64, edit: &Edit) -> Result<Vec<Value>, String> {
        let sequence = self.sequence();
        let position = |c: Char| match c {
            Char::Real(dot) => sequence.position_of(dot).ok_or_else(|| "no such character".to_owned()),
            Char::New { .. } => Err(format!("{} belongs to no live session", show(c))),
        };
        let caret = match edit.after {
            None => 0,
            Some(c) => position(c)? + 1,
        };
        let (mut low, mut high) = (caret, caret);
        if let Some((from, to)) = edit.remove {
            low = low.min(position(from)?);
            high = high.max(position(to)? + 1);
        }
        let text: Vec<char> = sequence.text().chars().collect();
        let start = words_before(&text, low, self.radius);
        let end = words_after(&text, high, self.radius);
        let session = self
            .replica
            .begin_session(self.author, now, &Branch::Main, self.key.clone(), start..end, caret - start)
            .map_err(|error| format!("no session: {error:?}"))?;
        self.sessions += 1;
        let slots = (start..end)
            .filter_map(|position| sequence.id_at(position))
            .map(|id| Slot::Kept { id, removed: false })
            .collect();
        let left = start.checked_sub(1).and_then(|before| sequence.id_at(before));
        let held: String = text[start..end].iter().collect();
        self.live = Some(Live { session, number: self.sessions, left, slots, typed: HashMap::new(), next_local: 1 });
        Ok(vec![
            json!({ "event": "session", "data": { "open": true, "run": provisional_run(self.sessions), "holds": held } }),
            json!({ "event": "log", "data": format!("session {} begins: claims {:?} and the character before it", provisional_run(self.sessions), held.replace(PARAGRAPH_BREAK, "¶")) }),
        ])
    }

    /// Ends the live session, if any: its result becomes one step and its claim is released (D3028, D3068). The
    /// window that typed in it is told which real id each provisional id became (`named`); the others get the step's
    /// text events and no longer a preview.
    fn end(&mut self, now: u64, why: &str) -> Vec<Value> {
        let Some(mut live) = self.live.take() else { return Vec::new() };
        let step = match self.replica.end_session(&mut live.session, now, &AllowAll) {
            Ok(ended) => ended.and_then(|ended| ended.step),
            Err(error) => return vec![json!({ "event": "log", "data": format!("the store failed: {error:?}") })],
        };
        let run = provisional_run(live.number);
        let mut ids: Vec<(u32, Dot)> = Vec::new();
        let mut summary = "nothing changed, no step".to_owned();
        if let Some(step) = &step {
            // The result's inserts take the step's dots in order, one chunk after the other (`Primitive::Insert`), and
            // its chunks are the new slots in the order they stand: so the k-th new slot gets the step's counter + k.
            let mut counter = step.id.counter;
            for slot in &live.slots {
                if let Slot::New(local) = *slot {
                    ids.push((local, Dot { opening: step.id.opening, counter }));
                    counter += 1;
                }
            }
            let sequence = self.sequence();
            let text: Vec<char> = sequence.text().chars().collect();
            let wrong = ids.iter().filter(|(local, dot)| {
                let at = sequence.position_of(*dot).and_then(|position| text.get(position));
                at != live.typed.get(local)
            });
            let wrong = wrong.count();
            let (inserts, deletes) = step.payload.0.iter().fold((0, 0), |(i, d), p| match p {
                Primitive::Delete { .. } => (i, d + 1),
                _ => (i + 1, d),
            });
            summary = format!(
                "one step ({} insert{}, {} delete), {} typed, {} got ids, {} typed and deleted again got none{}",
                inserts,
                if inserts == 1 { "" } else { "s" },
                deletes,
                live.next_local - 1,
                ids.len(),
                live.next_local as usize - 1 - ids.len(),
                if wrong == 0 { String::new() } else { format!(" — {wrong} IDS WRONG") }
            );
        }
        for &(local, dot) in &ids {
            self.named.insert((live.number, local), dot);
        }
        vec![
            json!({ "event": "named", "data": { "run": run, "ids": ranges(&ids) } }),
            json!({ "event": "session", "data": { "open": false, "run": run } }),
            json!({ "event": "log", "data": format!("session {run} ends ({why}): {summary}; released") }),
            self.others(),
        ]
    }

    /// What another device sees: the history's text, with the live session's preview in place of its stretch.
    fn others(&self) -> Value {
        let sequence = self.sequence();
        let text: Vec<char> = sequence.text().chars().collect();
        let Some(live) = &self.live else {
            return json!({ "event": "others", "data": { "before": text.iter().collect::<String>(), "preview": "", "after": "" } });
        };
        let kept: Vec<usize> = live
            .slots
            .iter()
            .filter_map(|slot| match slot {
                Slot::Kept { id, .. } => sequence.position_of(*id),
                Slot::New(_) => None,
            })
            .collect();
        let start = live.left.and_then(|dot| sequence.position_of(dot)).map_or(0, |p| p + 1);
        let end = kept.last().map_or(start, |&last| last + 1);
        json!({ "event": "others", "data": {
            "before": text[..start].iter().collect::<String>(),
            "preview": live.session.preview(),
            "after": text[end..].iter().collect::<String>(),
        } })
    }
}

/// Whether the edit names only places of the live session's locked text.
fn covers(live: &Live, edit: &Edit) -> bool {
    let after = live.cursor_after(edit.after).is_some();
    let remove = edit.remove.is_none_or(|(from, to)| live.visible_index(from).is_some() && live.visible_index(to).is_some());
    after && remove
}

fn provisional_run(session: u32) -> String {
    format!("~{session}")
}

fn opening_hex(opening: OpeningId) -> String {
    opening.to_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn wire(c: Char) -> Value {
    match c {
        Char::Real(dot) => json!([opening_hex(dot.opening), dot.counter]),
        Char::New { session, local } => json!([provisional_run(session), local]),
    }
}

fn show(c: Char) -> String {
    wire(c).to_string()
}

fn parse(value: &Value) -> Result<Char, String> {
    let (Some(run), Some(counter)) = (value[0].as_str(), value[1].as_u64()) else {
        return Err(format!("not a character id: {value}"));
    };
    if let Some(session) = run.strip_prefix('~') {
        let session = session.parse().map_err(|_| format!("bad run {run}"))?;
        let local = u32::try_from(counter).map_err(|_| "bad counter".to_owned())?;
        return Ok(Char::New { session, local });
    }
    let opening = u64::from_str_radix(run, 16).map_err(|_| format!("bad run {run}"))?;
    Ok(Char::Real(Dot { opening: OpeningId::from_random(opening), counter }))
}

/// The visible text as protocol 4's runs: consecutive characters with consecutive dots of one opening.
fn runs(sequence: &Sequence<char>) -> Vec<Value> {
    let mut out: Vec<(Dot, String)> = Vec::new();
    for (position, character) in sequence.text().chars().enumerate() {
        let dot = sequence.id_at(position).expect("a visible character");
        match out.last_mut() {
            Some((first, text)) if first.opening == dot.opening && first.counter + text.chars().count() as u64 == dot.counter => {
                text.push(character);
            }
            _ => out.push((dot, character.to_string())),
        }
    }
    out.into_iter()
        .map(|(dot, text)| json!({ "run": opening_hex(dot.opening), "start": dot.counter, "text": text }))
        .collect()
}

/// `named`'s ids as ranges: provisional `[run, from]` to real `[run, to]`, `count` characters on.
fn ranges(ids: &[(u32, Dot)]) -> Vec<Value> {
    let mut out: Vec<(u32, Dot, u64)> = Vec::new();
    for &(local, dot) in ids {
        match out.last_mut() {
            Some((from, to, count))
                if u64::from(*from) + *count == u64::from(local) && to.opening == dot.opening && to.counter + *count == dot.counter =>
            {
                *count += 1;
            }
            _ => out.push((local, dot, 1)),
        }
    }
    out.into_iter()
        .map(|(from, to, count)| json!({ "from": from, "to": [opening_hex(to.opening), to.counter], "count": count }))
        .collect()
}

fn is_gap(c: char) -> bool {
    c.is_whitespace() || c == PARAGRAPH_BREAK
}

/// The position `words` words before `position`, but not before the paragraph's text: the paragraph's break is then
/// the character before the stretch, which a session holds (D3068), and nothing of the paragraph above is (D3121).
fn words_before(text: &[char], mut position: usize, words: usize) -> usize {
    for _ in 0..words {
        while position > 0 && is_gap(text[position - 1]) && text[position - 1] != PARAGRAPH_BREAK {
            position -= 1;
        }
        while position > 0 && !is_gap(text[position - 1]) {
            position -= 1;
        }
    }
    position
}

/// The position `words` words after `position`, but not past the paragraph's end: the next break is not held.
fn words_after(text: &[char], mut position: usize, words: usize) -> usize {
    for _ in 0..words {
        while position < text.len() && is_gap(text[position]) && text[position] != PARAGRAPH_BREAK {
            position += 1;
        }
        while position < text.len() && !is_gap(text[position]) {
            position += 1;
        }
    }
    position
}
