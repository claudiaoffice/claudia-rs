//! # The terminal editor
//!
//! This is the main thread. It owns the document copy (`Replica`), the open connections,
//! the locks it knows about and, while you hold a lock, your lock session. It runs one
//! loop, about 20 times a second:
//!
//! 1. take every network event out of the channel and handle it;
//! 2. wait up to 50 ms for a key press and handle it;
//! 3. redraw the screen if anything changed.
//!
//! The cursor is stored as an *anchor* (the id of the character left of it), not as a
//! position. Try it: put your cursor in the middle of a word, and let someone else type
//! above it. Your cursor stays next to the same letter.
//!
//! ## Locks on screen
//!
//! Ctrl-L locks `LOCK_RADIUS` characters on each side of your cursor, and Ctrl-L again
//! releases them. Your locked text is green; text others have locked is yellow and shows
//! their live preview. While you hold a lock, your cursor stays inside your locked text and
//! your typing goes into the lock session (`lock.rs`) instead of straight into the document.

use std::collections::HashMap;
use std::io::{self, Stdout, Write};
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use crossterm::cursor::{MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::style::{Color, Print, ResetColor, SetForegroundColor};
use crossterm::terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::{execute, queue};

use crate::id_list::ElementId;
use crate::lock::{Lock, Session, LOCK_RADIUS};
use crate::net::{ConnId, Connections, Message, Net, NetEvent};
use crate::replica::{Op, Replica};

/// How a character on screen is coloured.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Normal,
    /// In the text you have locked.
    Mine,
    /// In text someone else has locked.
    Theirs,
}

/// A locked stretch as it is drawn: where it starts among the visible characters, how many
/// characters of the document it covers, and what to show instead (your session, or
/// someone's preview).
struct Region {
    start: usize,
    count: usize,
    shown: Vec<char>,
    style: Style,
    label: String,
}

/// The text as it is drawn (see `Editor::display`).
struct Display {
    /// Every character with its colour.
    chars: Vec<(char, Style)>,
    /// The cursor's place among `chars`.
    cursor: usize,
    /// For each locked line: who holds it, and its line number.
    locks: Vec<(String, usize)>,
}

/// Everything the editor needs. Only the main thread ever touches it.
pub struct Editor {
    replica: Replica,
    connections: Connections,
    net: Net,
    port: u16,
    /// The character left of the cursor (`None` = cursor at the very start).
    cursor: Option<ElementId>,
    /// Your lock session, while you hold a lock.
    session: Option<Session>,
    /// Locks other devices hold, by device id.
    locks: HashMap<String, Lock>,
    /// The newest preview of each of those locked stretches, by device id: (seq, text).
    previews: HashMap<String, (u64, String)>,
    /// The `seq` of our own last preview.
    preview_seq: u64,
    /// Show the runs under the text?
    inspector: bool,
    /// One line telling what happened last, for the status bar.
    status: String,
    quit: bool,
}

/// Puts the terminal into "raw" mode (every key press arrives at once, nothing is echoed)
/// on a separate screen, and puts it back when dropped.
///
/// `Drop` is Rust's destructor: it runs automatically when the value goes out of scope,
/// also when the program stops with an error. So the terminal is always restored.
struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<TerminalGuard> {
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen)?;
        Ok(TerminalGuard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), LeaveAlternateScreen, Show);
        let _ = terminal::disable_raw_mode();
    }
}

impl Editor {
    pub fn new(replica: Replica, net: Net, port: u16) -> Editor {
        Editor {
            replica,
            connections: Connections::default(),
            net,
            port,
            cursor: None,
            session: None,
            locks: HashMap::new(),
            previews: HashMap::new(),
            preview_seq: 0,
            inspector: false,
            status: format!(
                "Type to write. Ctrl-L locks {LOCK_RADIUS} characters on each side of your cursor."
            ),
            quit: false,
        }
    }

    /// The main loop. Returns when the person presses Ctrl-Q.
    pub fn run(mut self, events: Receiver<NetEvent>) -> io::Result<()> {
        let _guard = TerminalGuard::enter()?;
        let mut out = io::stdout();
        let mut dirty = true; // does the screen need a redraw?

        while !self.quit {
            // 1. Network events. `try_recv` never waits: it returns `Empty` when the
            //    channel has nothing for us right now.
            loop {
                match events.try_recv() {
                    Ok(event) => {
                        self.handle_net_event(event);
                        dirty = true;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break,
                }
            }

            // 2. Keyboard (and terminal resizes), waiting at most 50 ms.
            if event::poll(Duration::from_millis(50))? {
                match event::read()? {
                    // Windows reports key releases too; we only want presses.
                    Event::Key(key) if key.kind == KeyEventKind::Press => {
                        self.handle_key(key);
                        dirty = true;
                    }
                    Event::Resize(_, _) => dirty = true,
                    _ => {}
                }
            }

            // 3. Redraw.
            if dirty {
                self.render(&mut out)?;
                dirty = false;
            }
        }
        // Quitting while holding a lock: send the session first, so nothing is lost and
        // nobody is left waiting for our lock.
        self.release("");
        Ok(())
    }

    // ---------------------------------------------------------------------------------
    // Network events
    // ---------------------------------------------------------------------------------

    fn handle_net_event(&mut self, event: NetEvent) {
        match event {
            NetEvent::Connected { conn, writer } => {
                if self.net.offline.load(Ordering::SeqCst) {
                    // A connection that was being set up just as we went offline.
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                    return;
                }
                self.connections.add(conn, writer);
                self.introduce(conn);
            }
            NetEvent::Received { conn, message } => {
                if self.net.offline.load(Ordering::SeqCst) {
                    return; // a last message that was on its way when we went offline
                }
                match message {
                    Message::Hello {
                        replica,
                        author,
                        have,
                    } => {
                        // Forget any lock we have on file for this device: if it still holds
                        // one, it sends it again right after this hello (see `introduce`).
                        // Without this, a lock released while offline would stay forever,
                        // because its "Unlock" message never left the device.
                        if self.locks.remove(&replica).is_some() {
                            self.previews.remove(&replica);
                        }
                        // Send exactly what they lack: our own ops AND everybody else's.
                        let missing = self.replica.missing_for(&have);
                        if !missing.is_empty() {
                            self.status =
                                format!("Sent {} missing ops to {author}.", missing.len());
                            self.connections.send(conn, &Message::Ops { ops: missing });
                        }
                        self.connections.names.insert(conn, author);
                    }
                    Message::Ops { ops } => self.receive_ops(conn, ops),
                    Message::Lock { lock } => self.receive_lock(conn, lock),
                    Message::Unlock { replica } => {
                        if self.locks.remove(&replica).is_some() {
                            self.previews.remove(&replica);
                            self.connections
                                .broadcast(&Message::Unlock { replica }, Some(conn));
                        }
                    }
                    Message::Preview { replica, seq, text } => {
                        // Keep it only if it is newer than what we have; pass on only then,
                        // so the passing-on stops.
                        let newer = self.previews.get(&replica).is_none_or(|(s, _)| seq > *s);
                        if replica != self.replica.replica_id && newer {
                            self.previews.insert(replica.clone(), (seq, text.clone()));
                            let message = Message::Preview { replica, seq, text };
                            self.connections.broadcast(&message, Some(conn));
                        }
                    }
                }
            }
            NetEvent::Closed { conn } => self.connections.remove(conn),
        }
    }

    /// The first messages on a new connection: hello, then every lock we know of, so a
    /// peer that just arrived learns who is editing where.
    fn introduce(&mut self, conn: ConnId) {
        let hello = Message::Hello {
            replica: self.replica.replica_id.clone(),
            author: self.replica.author.clone(),
            have: self.replica.version_vector(),
        };
        self.connections.send(conn, &hello);
        let mut messages = Vec::new();
        if let Some(session) = &self.session {
            messages.push(Message::Lock {
                lock: session.lock.clone(),
            });
            messages.push(Message::Preview {
                replica: self.replica.replica_id.clone(),
                seq: self.preview_seq,
                text: session.text(),
            });
        }
        for (replica, lock) in &self.locks {
            messages.push(Message::Lock { lock: lock.clone() });
            if let Some((seq, text)) = self.previews.get(replica) {
                messages.push(Message::Preview {
                    replica: replica.clone(),
                    seq: *seq,
                    text: text.clone(),
                });
            }
        }
        for message in &messages {
            self.connections.send(conn, message);
        }
    }

    /// Apply ops that came from connection `from`, and pass on whatever was new to us to
    /// everyone else. Ops we had already are not passed on, so the passing-on stops.
    fn receive_ops(&mut self, from: ConnId, ops: Vec<Op>) {
        let mut new_ops = Vec::new();
        for op in ops {
            new_ops.extend(self.replica.receive(op));
        }
        if new_ops.is_empty() {
            return;
        }
        // Show whose work arrived, e.g. "Received 5 ops (Ben, Cem)."
        let mut authors: Vec<&str> = new_ops.iter().map(|op| op.author.as_str()).collect();
        authors.sort();
        authors.dedup();
        self.status = format!("Received {} ops ({}).", new_ops.len(), authors.join(", "));
        self.connections
            .broadcast(&Message::Ops { ops: new_ops }, Some(from));
    }

    /// Someone claims a lock. Remember it and pass it on. If it overlaps our own lock and
    /// was claimed first (by the rule every peer applies), we give way: our session is sent
    /// at once, as the conditions allow, and our lock ends.
    fn receive_lock(&mut self, from: ConnId, lock: Lock) {
        if lock.replica == self.replica.replica_id || self.locks.get(&lock.replica) == Some(&lock) {
            return;
        }
        self.locks.insert(lock.replica.clone(), lock.clone());
        let theirs_first = self.session.as_ref().is_some_and(|session| {
            lock.overlaps(&session.lock, self.replica.list()) && lock.wins_over(&session.lock)
        });
        if theirs_first {
            self.release(&format!("{}'s lock on this text came first. ", lock.owner));
        }
        self.connections
            .broadcast(&Message::Lock { lock }, Some(from));
    }

    /// Our own new ops go to everybody we are connected to.
    fn publish(&mut self, ops: Vec<Op>) {
        if !ops.is_empty() {
            self.connections.broadcast(&Message::Ops { ops }, None);
        }
    }

    /// Tell everybody how our locked line looks now.
    fn publish_preview(&mut self) {
        if let Some(session) = &self.session {
            self.preview_seq += 1;
            let message = Message::Preview {
                replica: self.replica.replica_id.clone(),
                seq: self.preview_seq,
                text: session.text(),
            };
            self.connections.broadcast(&message, None);
        }
    }

    // ---------------------------------------------------------------------------------
    // Locks
    // ---------------------------------------------------------------------------------

    /// Ctrl-L without a lock: lock `LOCK_RADIUS` characters on each side of the cursor.
    fn take_lock(&mut self) {
        let list = self.replica.list();
        let (left, right) = list.around(self.cursor.as_ref(), LOCK_RADIUS);
        let lock = Lock {
            replica: self.replica.replica_id.clone(),
            owner: self.replica.author.clone(),
            left,
            right,
            claim: self.replica.lamport(),
        };
        if let Some(other) = self.locks.values().find(|l| l.overlaps(&lock, list)) {
            self.status = format!("{} has locked text here.", other.owner);
            return;
        }
        // The cursor inside the locked text: visible characters before it, minus those
        // before the locked text.
        let line_start = list.visible_before(lock.left.as_ref());
        let cursor = list.visible_before(self.cursor.as_ref()) - line_start;
        let session = Session::start(lock.clone(), list, cursor);
        self.session = Some(session);
        self.connections.broadcast(&Message::Lock { lock }, None);
        self.publish_preview();
        self.status = format!(
            "Locked ±{LOCK_RADIUS} characters. Typing stays in the green text until you release (Ctrl-L)."
        );
    }

    /// End the lock session: turn it into ops, send them, release the lock. `reason` is
    /// put in front of the status message.
    fn release(&mut self, reason: &str) {
        // `take()` moves the session out of `self.session` and leaves `None` behind.
        let Some(session) = self.session.take() else {
            return;
        };
        let list = self.replica.list();
        let line_start = list.visible_before(session.lock.left.as_ref());
        let cursor_in_line = session.cursor;
        let finished = session.finish();

        let mut ops = Vec::new();
        for (after, text) in &finished.inserts {
            ops.push(self.replica.local_insert_text(after.clone(), text));
        }
        let deletes = !finished.deletes.is_empty();
        if deletes {
            ops.push(self.replica.local_delete_many(finished.deletes));
        }
        // Put the cursor back where it was in the locked text, now as an anchor.
        let index = line_start + cursor_in_line;
        self.cursor = index
            .checked_sub(1)
            .and_then(|i| self.replica.list().visible_id(i));

        self.status = format!(
            "{reason}Released: {} insert op{}, {} delete op; {} typed character{} never left this machine.",
            finished.inserts.len(),
            if finished.inserts.len() == 1 { "" } else { "s" },
            usize::from(deletes),
            finished.dropped,
            if finished.dropped == 1 { "" } else { "s" },
        );
        self.publish(ops);
        let unlock = Message::Unlock {
            replica: self.replica.replica_id.clone(),
        };
        self.connections.broadcast(&unlock, None);
    }

    /// Who has locked the place where typing after `after` would land, if anyone.
    fn insert_locked_by(&self, after: Option<&ElementId>) -> Option<String> {
        let list = self.replica.list();
        self.locks
            .values()
            .find(|lock| lock.covers_insert(list, after))
            .map(|lock| lock.owner.clone())
    }

    /// Who has locked the character `id`, if anyone.
    fn delete_locked_by(&self, id: &ElementId) -> Option<String> {
        let list = self.replica.list();
        self.locks
            .values()
            .find(|lock| lock.covers_char(list, id))
            .map(|lock| lock.owner.clone())
    }

    // ---------------------------------------------------------------------------------
    // Keys
    // ---------------------------------------------------------------------------------

    fn handle_key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Char('q') | KeyCode::Char('c') if ctrl => self.quit = true,
            KeyCode::Char('o') if ctrl => self.toggle_offline(),
            KeyCode::Char('t') if ctrl => self.inspector = !self.inspector,
            KeyCode::Char('l') if ctrl => {
                if self.session.is_some() {
                    self.release("");
                } else {
                    self.take_lock();
                }
            }
            KeyCode::Char('b') if ctrl => {
                self.locks.clear();
                self.previews.clear();
                self.status = "Forgot all other locks (use it if a holder crashed).".to_string();
            }
            KeyCode::Char(_) if ctrl => {} // other Ctrl combinations do nothing
            _ if self.session.is_some() => self.session_key(key.code),
            KeyCode::Char(ch) => self.type_char(ch),
            KeyCode::Enter => self.type_char('\n'),
            KeyCode::Backspace => self.backspace(),
            KeyCode::Delete => self.delete_forward(),
            KeyCode::Left => self.move_left(),
            KeyCode::Right => {
                if let Some(next) = self.replica.list().visible_after(self.cursor.as_ref()) {
                    self.cursor = Some(next);
                }
            }
            KeyCode::Home => self.cursor = None,
            KeyCode::End => self.cursor = self.replica.list().last_visible(),
            _ => {}
        }
    }

    /// Keys while we hold a lock: they edit the session, and others get a preview.
    fn session_key(&mut self, code: KeyCode) {
        // `as_mut()` turns `&mut Option<Session>` into `Option<&mut Session>`.
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let edited = match code {
            KeyCode::Char(ch) => {
                session.type_char(ch);
                true
            }
            KeyCode::Enter => {
                session.type_char('\n');
                true
            }
            KeyCode::Backspace => session.backspace(),
            KeyCode::Delete => session.delete_forward(),
            KeyCode::Left => {
                session.left();
                false
            }
            KeyCode::Right => {
                session.right();
                false
            }
            KeyCode::Home => {
                session.home();
                false
            }
            KeyCode::End => {
                session.end();
                false
            }
            _ => false,
        };
        if edited {
            self.publish_preview();
        } else if matches!(code, KeyCode::Backspace | KeyCode::Delete) {
            self.status = "That is the edge of your locked text.".to_string();
        }
    }

    /// Insert after the cursor's anchor; the new character becomes the new anchor.
    fn type_char(&mut self, ch: char) {
        if let Some(owner) = self.insert_locked_by(self.cursor.as_ref()) {
            self.status = format!("{owner} has locked text here.");
            return;
        }
        let op = self.replica.local_insert(self.cursor.clone(), ch);
        self.cursor = Some(op.id.clone());
        self.publish(vec![op]);
    }

    /// Delete the visible character left of the cursor.
    fn backspace(&mut self) {
        let list = self.replica.list();
        let Some(target) = list.visible_at_or_before(self.cursor.as_ref()) else {
            return; // nothing left of the cursor
        };
        if let Some(owner) = self.delete_locked_by(&target) {
            self.status = format!("{owner} has locked text here.");
            return;
        }
        // The cursor moves to the visible character before the deleted one.
        self.cursor = list.visible_before_element(&target);
        let op = self.replica.local_delete(target);
        self.publish(vec![op]);
    }

    /// Delete the visible character right of the cursor. The cursor stays.
    fn delete_forward(&mut self) {
        let Some(target) = self.replica.list().visible_after(self.cursor.as_ref()) else {
            return;
        };
        if let Some(owner) = self.delete_locked_by(&target) {
            self.status = format!("{owner} has locked text here.");
            return;
        }
        let op = self.replica.local_delete(target);
        self.publish(vec![op]);
    }

    fn move_left(&mut self) {
        let list = self.replica.list();
        if let Some(current) = list.visible_at_or_before(self.cursor.as_ref()) {
            self.cursor = list.visible_before_element(&current);
        }
    }

    fn toggle_offline(&mut self) {
        // `fetch_xor(true)` flips the flag and returns its old value.
        let was_offline = self.net.offline.fetch_xor(true, Ordering::SeqCst);
        if was_offline {
            self.status = "Online again: catching up with whoever is reachable.".to_string();
        } else {
            self.connections.close_all();
            self.status = "Offline. Keep typing; it syncs when you go online.".to_string();
        }
    }

    // ---------------------------------------------------------------------------------
    // Drawing
    // ---------------------------------------------------------------------------------

    /// The locked stretches to draw specially: ours (showing the session) and others'
    /// (showing their preview, if one has arrived), sorted by position, without overlaps.
    fn regions(&self) -> Vec<Region> {
        let list = self.replica.list();
        let mut regions: Vec<Region> = Vec::new();
        if let Some(session) = &self.session {
            if let Some((start, count)) = session.lock.visible_span(list) {
                regions.push(Region {
                    start,
                    count,
                    shown: session.text().chars().collect(),
                    style: Style::Mine,
                    label: "you".to_string(),
                });
            }
        }
        let mut others: Vec<&Lock> = self.locks.values().collect();
        others.sort_by_key(|lock| (lock.claim, lock.replica.clone()));
        let text: Vec<char> = self.replica.text().chars().collect();
        for lock in others {
            let Some((start, count)) = lock.visible_span(list) else {
                continue;
            };
            let overlaps = regions
                .iter()
                .any(|r| start < r.start + r.count.max(1) && r.start < start + count.max(1));
            if overlaps {
                continue; // a losing claim that has not given way yet
            }
            let shown = match self.previews.get(&lock.replica) {
                Some((_, preview)) => preview.chars().collect(),
                None => text[start..start + count].to_vec(),
            };
            regions.push(Region {
                start,
                count,
                shown,
                style: Style::Theirs,
                label: lock.owner.clone(),
            });
        }
        regions.sort_by_key(|r| r.start);
        regions
    }

    /// The text as it is drawn: the document with every locked stretch replaced by what it
    /// shows, each character with its colour. Also the cursor's place in it, and for each
    /// region the line it starts on.
    fn display(&self) -> Display {
        let text: Vec<char> = self.replica.text().chars().collect();
        let regions = self.regions();
        let base_cursor = self.replica.list().visible_before(self.cursor.as_ref());

        let mut shown = Vec::new();
        let mut cursor = None;
        let mut labels = Vec::new();
        let mut done = 0; // characters of `text` already copied
        for region in &regions {
            // The part before this region, unchanged.
            if self.session.is_none() && cursor.is_none() && base_cursor <= region.start {
                cursor = Some(shown.len() + base_cursor - done);
            }
            shown.extend(text[done..region.start].iter().map(|c| (*c, Style::Normal)));
            let line = shown.iter().filter(|(c, _)| *c == '\n').count() + 1;
            labels.push((region.label.clone(), line));
            // Our own cursor is inside our session; a cursor inside someone else's locked
            // stretch is shown at its start.
            if region.style == Style::Mine {
                if let Some(session) = &self.session {
                    cursor = Some(shown.len() + session.cursor);
                }
            } else if self.session.is_none()
                && cursor.is_none()
                && base_cursor < region.start + region.count
            {
                cursor = Some(shown.len());
            }
            shown.extend(region.shown.iter().map(|c| (*c, region.style)));
            done = region.start + region.count;
        }
        if cursor.is_none() {
            cursor = Some(shown.len() + base_cursor.saturating_sub(done));
        }
        shown.extend(text[done..].iter().map(|c| (*c, Style::Normal)));
        Display {
            chars: shown,
            cursor: cursor.unwrap_or(0),
            locks: labels,
        }
    }

    fn render(&self, out: &mut Stdout) -> io::Result<()> {
        let (width, height) = terminal::size()?;
        let (width, height) = (width.max(20) as usize, height.max(10) as usize);
        let offline = self.net.offline.load(Ordering::SeqCst);

        let mut names: Vec<&str> = self
            .connections
            .names
            .values()
            .map(|s| s.as_str())
            .collect();
        names.sort();
        names.dedup();
        let text = self.replica.text();
        let display = self.display();
        let locks: Vec<String> = display
            .locks
            .iter()
            .map(|(who, line)| format!("{who} (line {line})"))
            .collect();
        let (runs, depth) = self.replica.list().shape();
        let header = [
            format!(
                " {} · device {} · port {} · {} · connections: {} ({})",
                self.replica.author,
                self.replica.replica_id,
                self.port,
                if offline { "OFFLINE" } else { "online" },
                self.connections.count(),
                names.join(", ")
            ),
            format!(
                " fingerprint {:08x} · {} chars in {runs} runs, tree depth {depth} · {} ops in history · {} waiting",
                fingerprint(&text),
                text.chars().count(),
                self.replica.history().len(),
                self.replica.pending_len()
            ),
            format!(
                " locks: {}",
                if locks.is_empty() { "none".to_string() } else { locks.join(" · ") }
            ),
            format!(" {}", self.status),
            " Ctrl-L lock/release · Ctrl-O offline · Ctrl-T runs · Ctrl-B forget locks · Ctrl-Q quit"
                .to_string(),
        ];

        // `queue!` collects drawing commands; `flush` sends them in one go (no flicker).
        queue!(out, Clear(ClearType::All))?;
        for (row, line) in header.iter().enumerate() {
            queue!(out, MoveTo(0, row as u16), Print(clip(line, width)))?;
        }
        queue!(out, MoveTo(0, 5), Print("─".repeat(width)))?;

        // Split the screen: text on top, the inspector (if shown) below.
        let text_top = 6;
        let inspector_height = if self.inspector {
            (height / 2).min(14)
        } else {
            0
        };
        let text_height = height.saturating_sub(text_top + inspector_height).max(1);

        let (rows, cursor_row, cursor_col) = layout(&display.chars, width, display.cursor);
        let first_row = cursor_row.saturating_sub(text_height.saturating_sub(1));
        for (i, row) in rows.iter().skip(first_row).take(text_height).enumerate() {
            queue!(out, MoveTo(0, (text_top + i) as u16))?;
            print_styled(out, row)?;
        }

        if self.inspector {
            let top = height - inspector_height;
            self.render_inspector(out, width, top, inspector_height - 1)?;
        }

        let screen_row = text_top + cursor_row - first_row;
        queue!(out, MoveTo(cursor_col as u16, screen_row as u16))?;
        out.flush()
    }

    /// The runs around the cursor, tombstones included: what the algorithm really stores.
    fn render_inspector(
        &self,
        out: &mut Stdout,
        width: usize,
        top: usize,
        lines: usize,
    ) -> io::Result<()> {
        let title = "── runs around the cursor (▶ = holds the cursor's anchor, ✗ = deleted) ";
        queue!(out, MoveTo(0, top as u16), Print(clip(title, width)))?;
        let half = lines / 2;
        let runs = self.replica.list().runs_around(
            self.cursor.as_ref(),
            half,
            lines.saturating_sub(half + 1),
        );
        for (i, (holds_anchor, run)) in runs.iter().enumerate() {
            let marker = if *holds_anchor { "▶" } else { " " };
            let text: String = run
                .text
                .iter()
                .map(|c| match c {
                    '\n' => '⏎',
                    ' ' => '␣',
                    c => *c,
                })
                .collect();
            let line = format!(
                "{marker} {}:{}–{}  lamport {}–{}  {} \"{}\"",
                run.bunch,
                run.start,
                run.start + run.len() as u64 - 1,
                run.lamport,
                run.lamport + run.len() as u64 - 1,
                if run.deleted { "✗" } else { " " },
                text
            );
            queue!(
                out,
                MoveTo(0, (top + 1 + i) as u16),
                Print(clip(&line, width))
            )?;
        }
        Ok(())
    }
}

/// Print one row, switching colour where the style changes.
fn print_styled(out: &mut Stdout, row: &[(char, Style)]) -> io::Result<()> {
    let mut current = Style::Normal;
    for (ch, style) in row {
        if *style != current {
            match style {
                Style::Normal => queue!(out, ResetColor)?,
                Style::Mine => queue!(out, SetForegroundColor(Color::Green))?,
                Style::Theirs => queue!(out, SetForegroundColor(Color::Yellow))?,
            }
            current = *style;
        }
        queue!(out, Print(ch))?;
    }
    queue!(out, ResetColor)
}

/// Break the text into screen rows of at most `width` characters, at newlines and at the
/// right edge. Also returns the row and column of the cursor, which sits before the
/// character number `cursor_index`. Generic over `T` so it works for plain characters
/// (in the tests) and for characters with a colour (on screen); `Copy` means T can be
/// copied freely, and the function only needs to know which T is a newline.
fn layout<T: Copy + IsNewline>(
    text: &[T],
    width: usize,
    cursor_index: usize,
) -> (Vec<Vec<T>>, usize, usize) {
    let mut rows: Vec<Vec<T>> = vec![Vec::new()];
    let mut col = 0;
    let mut cursor = (0, 0);
    for (i, item) in text.iter().enumerate() {
        if i == cursor_index {
            cursor = (rows.len() - 1, col);
        }
        if item.is_newline() {
            rows.push(Vec::new());
            col = 0;
            continue;
        }
        if col == width {
            rows.push(Vec::new());
            col = 0;
            if i == cursor_index {
                cursor = (rows.len() - 1, 0);
            }
        }
        rows.last_mut().expect("rows is never empty").push(*item);
        col += 1;
    }
    if cursor_index >= text.len() {
        // Cursor at the very end. If the last row is full, the cursor starts a new one.
        if col == width {
            rows.push(Vec::new());
            col = 0;
        }
        cursor = (rows.len() - 1, col);
    }
    (rows, cursor.0, cursor.1)
}

/// A tiny trait ("interface"), so that `layout` can ask any item whether it is a newline.
trait IsNewline {
    fn is_newline(&self) -> bool;
}

impl IsNewline for char {
    fn is_newline(&self) -> bool {
        *self == '\n'
    }
}

impl IsNewline for (char, Style) {
    fn is_newline(&self) -> bool {
        self.0 == '\n'
    }
}

/// Cut a line to the screen width (counting characters, not bytes).
fn clip(line: &str, width: usize) -> String {
    line.chars().take(width).collect()
}

/// A short checksum of the text (FNV-1a). Equal numbers on all screens = equal copies.
fn fingerprint(text: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in text.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows_as_strings(rows: Vec<Vec<char>>) -> Vec<String> {
        rows.into_iter().map(|r| r.into_iter().collect()).collect()
    }

    #[test]
    fn layout_wraps_and_places_the_cursor() {
        let text: Vec<char> = "abcdef\ngh".chars().collect();
        let (rows, row, col) = layout(&text, 4, 8);
        assert_eq!(rows_as_strings(rows), vec!["abcd", "ef", "gh"]);
        assert_eq!((row, col), (2, 1)); // between "g" and "h"
    }

    #[test]
    fn layout_puts_the_cursor_at_the_end() {
        let text: Vec<char> = "abcd".chars().collect();
        let (rows, row, col) = layout(&text, 4, 4);
        assert_eq!(rows_as_strings(rows), vec!["abcd", ""]);
        assert_eq!((row, col), (1, 0));
    }
}
