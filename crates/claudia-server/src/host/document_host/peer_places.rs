//! Presence and previews between devices (Taiga #1061, D3162): what this device tells the others of where its windows
//! are and of what its live session types, and what it keeps of theirs. Of each opening's presence and each claim's
//! preview only the one with the greatest number is kept, and passed on to the other connections when it is news
//! here, so that a ring of devices ends. Presence is forgotten 5 s after it last came, and at once when every
//! connection it came on has closed; a preview stays while its claim holds, at most the longest session time after it
//! came (D3164). Neither is stored.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::people::Role;
use claudia_core::replication::{AuthorId, Branch, Dot, DotRange, LockEntry, OpeningId, Primitives, Step};
use claudia_core::storage::Store;

use super::sealed_places::{CheckedRecord, PlaceRead};
use super::{DocumentHost, HostNow, HostOutput, ShownTextChange};
use crate::host::{
    ConnectionEvent, ConnectionKey, PeerPlace, PeerWindowPlace, PresenceBody, PresenceBranch, PresenceCaret,
    PreviewBody, PreviewId, TypingPreview, Typist, author_colour,
};
use crate::sealed::SharedPlace;

/// How long presence is kept after it last came, in seconds (D3162): it is forgotten once more than this has passed.
pub const PRESENCE_KEPT: u64 = 5;

/// How often this device sends its presence when nothing changed, in seconds (D3162).
pub const PRESENCE_RESENT: u64 = 2;

/// The most openings whose presence a document host keeps (D3163): presence of more is not kept.
pub const PRESENCE_OPENINGS: usize = 256;

/// The most of these that one connection may have brought and that can't be read here, as while nobody is signed in: anybody can make up openings, and
/// would keep out those of who is there (D3321).
pub(super) const PRESENCES_UNREAD: usize = 64;

/// How many presences and previews that their openings didn't sign one connection may bring, until none from it is looked at any more: checking each takes long, and
/// no honest device passes one on.
const FORGED_PLACES: u32 = 64;

/// Of how many openings the greatest number is remembered once their presence is forgotten.
const NUMBERS_KEPT: usize = 4096;

/// The most previews that one connection may have brought whose claim is not here yet, or that came to a locked document (D3163):
/// more are not kept.
pub const PREVIEWS_WAITING: usize = 64;

/// What a document host keeps of presence and previews between devices.
#[derive(Debug, Default)]
pub(super) struct PeerPlaces {
    /// The connections that are sent presence and previews: those subscribed to them.
    subscribed: BTreeSet<ConnectionKey>,
    /// The latest presence of each other opening.
    presences: BTreeMap<OpeningId, PeerPresence>,
    /// The latest preview of each other device's claim.
    previews: BTreeMap<Dot, PeerPreview>,
    /// The records of the openings of both, as they were checked.
    pub(super) records: BTreeMap<OpeningId, CheckedRecord>,
    /// The number of the last presence read of each opening, also once it is forgotten: an older one that somebody sends again would show who has long
    /// left.
    last_numbers: BTreeMap<OpeningId, u64>,
    /// How many each connection brought that were forged.
    forged: BTreeMap<ConnectionKey, u32>,
    /// The number the next presence or preview of this device's own takes: one that grows, for every key.
    next_number: u64,
    /// This device's presence as last sent.
    own_presence: Option<OwnSent>,
    /// This device's preview as last sent, by its claim.
    own_preview: Option<(Dot, OwnSent)>,
    /// When each claim of another device that holds on main was first seen holding here, and when it was made on its
    /// author's clock: its held words go the longest session time after the earlier (D3065, D3164).
    claims_seen: BTreeMap<Dot, (u64, u64)>,
    /// The time of the last finishing step, in seconds.
    now: u64,
    /// The number this device names each window of another device by, while its presence is kept (D3178).
    window_ids: BTreeMap<(OpeningId, u64), u32>,
    /// The number the next window of another device is named by.
    next_window_id: u32,
}

/// Where held words stand: the character right before them, `None` at the head of the text, and the first and the
/// last of them that show, `None` when none shows.
type HeldPlace = (Option<Dot>, Option<(Dot, Dot)>);

/// The first number a window of another device is named by: far above the numbers of this device's own windows, which
/// count from 0 (D3178).
const FIRST_PEER_WINDOW_ID: u32 = 1 << 31;

/// One of this device's own presences or previews, as last sent.
#[derive(Debug)]
struct OwnSent {
    number: u64,
    /// What it says.
    plain: Vec<u8>,
    /// The same as it was sent, sealed.
    body: Vec<u8>,
    at: u64,
}

/// The latest presence of another opening.
#[derive(Debug)]
struct PeerPresence {
    number: u64,
    body: Vec<u8>,
    /// What it reads as; `None` for a body of another format, passed on but not shown, and while the document is locked.
    read: Option<PresenceBody>,
    /// When it last came.
    came_at: u64,
    /// The connections it came on with this number.
    came_on: BTreeSet<ConnectionKey>,
}

/// The latest preview of another device's claim.
#[derive(Debug)]
struct PeerPreview {
    number: u64,
    body: Vec<u8>,
    read: Option<PreviewBody>,
    /// Who types; `None` as long as it is not read, and where nothing is sealed.
    typist: Option<AuthorId>,
    /// When its claim's first preview came: it goes no later than the longest session time after (D3164).
    first_came: u64,
    /// The connection its latest came on.
    came_on: ConnectionKey,
}

impl PeerPlaces {
    /// The time by which something here is due: a presence to forget or to send again, or a preview to forget.
    pub(super) fn deadline(&self, longest: u64) -> Option<u64> {
        let forgetting = self
            .presences
            .values()
            .map(|presence| presence.came_at + PRESENCE_KEPT + 1);
        let previews = self.previews.values().map(|preview| preview.first_came + longest);
        // A claim whose words are shown waits for their time (D3176); one whose words went already waits for nothing
        // more: its release or the next command forgets it.
        let claims = self
            .claims_seen
            .values()
            .map(|&(seen, made)| seen.min(made) + longest)
            .filter(|&ends| ends > self.now);
        // A clock set back since the presence went out makes it due from now on, not once the clock is back there.
        let resend = (!self.subscribed.is_empty())
            .then(|| {
                self.own_presence
                    .as_ref()
                    .map(|own| own.at.min(self.now) + PRESENCE_RESENT)
            })
            .flatten();
        forgetting.chain(previews).chain(claims).chain(resend).min()
    }

    /// The document is locked: nothing of what others are doing is known any more, and this device's own opening has none.
    pub(super) fn locked(&mut self) {
        for presence in self.presences.values_mut() {
            presence.read = None;
        }
        for preview in self.previews.values_mut() {
            preview.read = None;
        }
        self.window_ids.clear();
        self.records.clear();
        self.own_presence = None;
        self.own_preview = None;
    }
}

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Subscribes `connection` to presence and previews: it is sent from now on every one this device makes or takes
    /// in that is news. Returns what it is sent first, at `now`: every presence and preview known here, this device's
    /// own among them, made now if it was never sent.
    pub fn subscribe_places(&mut self, connection: ConnectionKey, now: HostNow) -> Vec<PeerPlace> {
        self.places.subscribed.insert(connection);
        if self.places.own_presence.is_none() {
            let _ = self.own_presence_to_send(now.wall_seconds);
        }
        let places = &self.places;
        let own_presence = places.own_presence.iter().map(|own| PeerPlace::Presence {
            opening: self.folder.opening(),
            number: own.number,
            body: own.body.clone(),
        });
        let own_preview = places.own_preview.iter().map(|(claim, own)| PeerPlace::Preview {
            claim: *claim,
            number: own.number,
            body: own.body.clone(),
        });
        let presences = places.presences.iter().map(|(&opening, presence)| PeerPlace::Presence {
            opening,
            number: presence.number,
            body: presence.body.clone(),
        });
        let previews = places.previews.iter().map(|(&claim, preview)| PeerPlace::Preview {
            claim,
            number: preview.number,
            body: preview.body.clone(),
        });
        own_presence
            .chain(presences)
            .chain(own_preview)
            .chain(previews)
            .collect()
    }

    /// Takes in a presence or preview that came on `connection` at `now`: kept if its number is greater than the one
    /// kept of its key, and then passed on to every other connection subscribed; one of this device's own coming back
    /// is passed over.
    pub fn peer_place(&mut self, connection: ConnectionKey, place: &PeerPlace, now: HostNow) -> HostOutput {
        if self
            .places
            .forged
            .get(&connection)
            .is_some_and(|&forged| forged >= FORGED_PLACES)
        {
            return HostOutput::default();
        }
        let news = match place {
            PeerPlace::Presence { opening, number, body } => {
                self.presence_came(connection, *opening, *number, body, now)
            }
            PeerPlace::Preview { claim, number, body } => self.preview_came(connection, *claim, *number, body, now),
        };
        let mut output = HostOutput::default();
        if news {
            output.connections = self.place_to_subscribed(place, Some(connection));
        }
        self.finish(output, now, ShownTextChange::OnlyByWhatIsMade)
    }

    /// Forgets that `connection` is subscribed, and the presence that came only on it (D3162, D3164): its previews
    /// stay while their claims hold.
    pub fn forget_places_of(&mut self, connection: ConnectionKey, now: HostNow) -> HostOutput {
        let places = &mut self.places;
        places.subscribed.remove(&connection);
        places.forged.remove(&connection);
        places.presences.retain(|_, presence| {
            presence.came_on.remove(&connection);
            !presence.came_on.is_empty()
        });
        self.forget_peer_window_ids();
        self.finish(HostOutput::default(), now, ShownTextChange::OnlyByWhatIsMade)
    }

    /// The last step of the finishing step (D3094): sends the connections subscribed this device's presence when it
    /// changed or is due again, and its live session's preview when it changed.
    pub(super) fn share_places(&mut self, output: &mut HostOutput, now: HostNow) {
        if let Some(place) = self.own_presence_to_send(now.wall_seconds) {
            output.connections.extend(self.place_to_subscribed(&place, None));
        }
        if let Some(place) = self.own_preview_to_send(now.wall_seconds) {
            output.connections.extend(self.place_to_subscribed(&place, None));
        }
    }

    /// The windows of other devices on the device's branch, where each shows a caret or a selection of characters
    /// here: a place that names a character not here yet is shown once its step comes (D3162).
    pub(super) fn peer_window_places(&self) -> Vec<super::WindowPlace> {
        let here = self.version_vector();
        let branch = self.branch();
        self.places
            .presences
            .iter()
            .filter_map(|(&opening, presence)| Some((opening, presence.read.as_ref()?)))
            .filter(|(_, read)| on_branch(read.branch, branch) && !self.is_out(read.author))
            .flat_map(|(opening, read)| {
                read.windows.iter().map(move |place| super::WindowPlace {
                    window: super::PlaceWindow::OtherDevice(super::PeerWindow {
                        opening,
                        window: place.window,
                        id: self.peer_window_id(opening, place.window),
                        name: self.name_of(read.author).map(str::to_owned),
                    }),
                    caret: match place.caret {
                        Some(PresenceCaret::Start) => Some(claudia_composes::TextAnchor::Start),
                        Some(PresenceCaret::After(dot)) if here.contains(dot) => {
                            Some(claudia_composes::TextAnchor::After(dot))
                        }
                        _ => None,
                    },
                    selection: place
                        .selection
                        .filter(|&(first, last)| here.contains(first) && here.contains(last)),
                })
            })
            .filter(|place| place.caret.is_some() || place.selection.is_some())
            .collect()
    }

    /// The previews of other devices the device's windows are to show: only on main, where claims are made (D3061),
    /// and only once every character a preview names is here, as it often comes before its claim's steps (D3162). One whose
    /// lock session has its result here is shown no more, though the release is still on its way: the words would be there twice.
    pub(super) fn peer_previews(&self) -> Vec<TypingPreview> {
        if *self.branch() != Branch::Main {
            return Vec::new();
        }
        self.places
            .previews
            .iter()
            .filter_map(|(&claim, preview)| {
                let read = preview.read.as_ref().filter(|read| self.places_here(read))?;
                let may_type = preview.typist.is_none_or(|typist| self.is_shown_typing(typist));
                if self.result_is_here(claim) || !may_type {
                    return None;
                }
                Some(TypingPreview {
                    id: PreviewId::Claim(claim),
                    typist: Typist::OtherDevice(self.peer_name_of(claim.opening)),
                    after: read.after,
                    char_range: read.char_range,
                    text: read.text.clone(),
                    caret: u64::from(read.caret),
                })
            })
            .collect()
    }

    /// The words other devices hold on the device's branch, each by its claim's preview: only on main, where claims
    /// are made (D3061), and only while the claim is younger than the longest session time on its author's clock
    /// (D3065) and was first seen here less than that long ago (D3164): [`Self::forget_due_places`] forgets its
    /// preview then. A claim whose preview is not here is not shown, as its words cannot be placed without it.
    pub(super) fn peer_held_words(&self) -> Vec<super::HeldWords> {
        if *self.branch() != Branch::Main {
            return Vec::new();
        }
        let longest = self.lock_times.longest;
        let now = self.places.now;
        let opening = self.folder.opening();
        self.claims_on_main()
            .into_iter()
            .filter(|claim| claim.id.opening != opening && now < claim.time + longest)
            .filter(|claim| {
                let seen = self.places.claims_seen.get(&claim.id);
                seen.is_none_or(|&(seen, _)| now < seen + longest)
            })
            .filter_map(|claim| {
                let preview = self.places.previews.get(&claim.id);
                let (after, stretch) = match preview.and_then(|preview| preview.read.as_ref()) {
                    Some(read) if self.places_here(read) => (read.after, read.char_range),
                    _ => self.held_in_the_text(claim.holds())?,
                };
                Some(super::HeldWords {
                    holder: super::HeldBy::OtherDevice {
                        claim: claim.id,
                        name: self.peer_name_of(claim.id.opening),
                    },
                    after,
                    stretch,
                })
            })
            .collect()
    }

    /// Where the characters `holds` stand in main's text, for a claim whose preview is not here (D3176): the first and
    /// the last of them that show, and the character that shows before the first of them, deleted ones included, in
    /// the text's order. No stretch when none of them shows; `after` is then the character that shows before where they
    /// stand, `None` at the head of the text. `None` when none of them is in the text, which leaves nothing to draw.
    fn held_in_the_text(&self, holds: &[DotRange]) -> Option<HeldPlace> {
        let text = self.replica()?.content().text(&claudia_composes::body_key())?;
        let held = |dot: Dot| holds.iter().any(|range| range.overlaps(DotRange::of(dot)));
        let mut after = None;
        let mut first_held = false;
        let mut stretch: Option<(Dot, Dot)> = None;
        for element in text.elements() {
            if held(element.dot) {
                first_held = true;
                if element.is_visible() {
                    stretch = Some(stretch.map_or((element.dot, element.dot), |(first, _)| (first, element.dot)));
                }
            } else if !first_held && element.is_visible() {
                after = Some(element.dot);
            }
        }
        first_held.then_some((after, stretch))
    }

    /// The deadline of presence and previews: when one is to be forgotten or this device's presence sent again.
    pub(super) fn places_deadline(&self) -> Option<HostNow> {
        let longest = self.lock_times.longest;
        self.places
            .deadline(longest)
            .map(|wall_seconds| HostNow { wall_seconds })
    }

    /// Whether every character `preview` names is here.
    fn places_here(&self, preview: &PreviewBody) -> bool {
        let here = self.version_vector();
        let (first, last) = preview.char_range.unzip();
        [preview.after, first, last]
            .into_iter()
            .flatten()
            .all(|dot| here.contains(dot))
    }

    /// Whether the result of the lock session that made `claim` is here: a step of its opening made after the claim, as a device
    /// makes no other while it types in a lock session. Not known, so false, while the claim is not here.
    fn result_is_here(&self, claim: Dot) -> bool {
        let claimed = self.claims_on_main().into_iter().find(|entry| entry.id == claim);
        let Some(replica) = self.replica() else {
            return false;
        };
        let history = replica.history();
        if history.version_vector().last(claim.opening) == 0 {
            return false;
        }
        let of_its_opening = |step: &&Step<Primitives>| step.id.opening == claim.opening;
        let last = history.steps().iter().rev().find(of_its_opening);
        claimed
            .zip(last)
            .is_some_and(|(claimed, last)| last.lamport > claimed.lamport)
    }

    /// Whether `opening` is present: its latest presence is kept.
    pub(super) fn is_present(&self, opening: OpeningId) -> bool {
        self.places.presences.contains_key(&opening)
    }

    /// Whether `author` is a user of the document no more: where they are is not shown.
    fn is_out(&self, author: AuthorId) -> bool {
        self.people().is_some_and(|people| people.out(author).is_some())
    }

    /// Whether what `author` types is shown: as what they wrote, only of who may write and is confirmed.
    fn is_shown_typing(&self, author: AuthorId) -> bool {
        let user = self.people().and_then(|people| people.user(author));
        user.is_some_and(|user| user.confirmed && user.role != Role::Viewer)
    }

    /// The name of who opened `opening`, by its presence; `None` when that is not known here.
    pub(super) fn peer_name_of(&self, opening: OpeningId) -> Option<String> {
        let read = self.places.presences.get(&opening)?.read.as_ref()?;
        self.name_of(read.author).map(str::to_owned)
    }

    /// The claims that hold on main; none is known while the document is locked.
    fn claims_on_main(&self) -> Vec<&LockEntry> {
        self.replica().map_or_default(|replica| replica.claims(&Branch::Main))
    }

    /// What the presence `body` of `opening`, numbered `number`, reads as.
    fn read_presence(&mut self, opening: OpeningId, number: u64, body: &[u8]) -> PlaceRead<PresenceBody> {
        match self.read_place((opening, SharedPlace::Presence { number }), body, PresenceBody::decode) {
            // Somebody else's name under where they are.
            PlaceRead::Read(read, Some(user)) if read.author != user => PlaceRead::Never,
            read => read,
        }
    }

    /// What the preview `body` of `claim`, numbered `number`, reads as.
    fn read_preview(&mut self, claim: Dot, number: u64, body: &[u8]) -> PlaceRead<PreviewBody> {
        let what = SharedPlace::Preview {
            claim: claim.counter,
            number,
        };
        self.read_place((claim.opening, what), body, PreviewBody::decode)
    }

    /// Reads the presence and previews that could not be read as they came: the document was locked, or keys or people records were still to come.
    /// Those that are none are forgotten.
    pub(super) fn read_places(&mut self) {
        let mut presences = std::mem::take(&mut self.places.presences);
        let mut windows = Vec::new();
        presences.retain(|&opening, presence| {
            if presence.read.is_some() {
                return true;
            }
            match self.read_presence(opening, presence.number, &presence.body) {
                PlaceRead::Never | PlaceRead::Forged => return false,
                PlaceRead::Unread => {}
                PlaceRead::Read(read, _) => {
                    windows.push((opening, windows_of(Some(&read))));
                    presence.read = Some(read);
                }
            }
            true
        });
        let mut previews = std::mem::take(&mut self.places.previews);
        previews.retain(|&claim, preview| {
            if preview.read.is_some() {
                return true;
            }
            match self.read_preview(claim, preview.number, &preview.body) {
                PlaceRead::Never | PlaceRead::Forged => return false,
                PlaceRead::Unread => {}
                PlaceRead::Read(read, typist) => (preview.read, preview.typist) = (Some(read), typist),
            }
            true
        });
        self.places.presences = presences;
        self.places.previews = previews;
        for (opening, windows) in windows {
            self.name_peer_windows(opening, &windows);
        }
    }

    /// Keeps a presence that came on `connection`, if it is news: says whether it is.
    fn presence_came(
        &mut self,
        connection: ConnectionKey,
        opening: OpeningId,
        number: u64,
        body: &[u8],
        now: HostNow,
    ) -> bool {
        if opening == self.folder.opening() {
            return false;
        }
        if self
            .places
            .last_numbers
            .get(&opening)
            .is_some_and(|&last| number < last)
        {
            return false;
        }
        let presences = &mut self.places.presences;
        // Before its signatures are checked, which takes longer.
        match presences.get_mut(&opening) {
            Some(kept) if kept.number > number => return false,
            Some(kept) if kept.number == number => {
                // The same presence, come another way: it is forgotten only once every way it came has closed.
                if kept.body == body {
                    kept.came_on.insert(connection);
                }
                return false;
            }
            _ => {}
        }
        let read = match self.read_presence(opening, number, body) {
            PlaceRead::Never => return false,
            PlaceRead::Forged => return self.is_forged(connection),
            PlaceRead::Unread => None,
            PlaceRead::Read(read, _) => Some(read),
        };
        if !self.has_room_for(connection, opening, read.is_some()) {
            return false;
        }
        let numbers = &mut self.places.last_numbers;
        if read.is_some() && (numbers.len() < NUMBERS_KEPT || numbers.contains_key(&opening)) {
            numbers.insert(opening, number);
        }
        let windows = windows_of(read.as_ref());
        self.places.presences.insert(
            opening,
            PeerPresence {
                number,
                body: body.to_vec(),
                read,
                came_at: now.wall_seconds,
                came_on: BTreeSet::from([connection]),
            },
        );
        self.name_peer_windows(opening, &windows);
        true
    }

    /// `connection` brought something its opening didn't sign: no news.
    fn is_forged(&mut self, connection: ConnectionKey) -> bool {
        *self.places.forged.entry(connection).or_default() += 1;
        false
    }

    /// Whether there is room for the presence of `opening` that `connection` brought and that `is_read` here, or not. One that is takes the place of one that
    /// is not.
    fn has_room_for(&mut self, connection: ConnectionKey, opening: OpeningId, is_read: bool) -> bool {
        let presences = &mut self.places.presences;
        if presences.contains_key(&opening) {
            return true;
        }
        let of_it = |presence: &&PeerPresence| presence.read.is_none() && presence.came_on.contains(&connection);
        if !is_read && presences.values().filter(of_it).count() >= PRESENCES_UNREAD {
            return false;
        }
        if presences.len() < PRESENCE_OPENINGS {
            return true;
        }
        let unread = presences.iter().find(|(_, presence)| presence.read.is_none());
        let unread = unread.map(|(&opening, _)| opening).filter(|_| is_read);
        unread.is_some_and(|unread| presences.remove(&unread).is_some())
    }

    /// Names each window of `opening`'s presence, now `windows`, by a number of its own: one named before keeps its
    /// number, one gone from the presence loses it (D3178).
    fn name_peer_windows(&mut self, opening: OpeningId, windows: &[u64]) {
        let places = &mut self.places;
        places
            .window_ids
            .retain(|&(of, window), _| of != opening || windows.contains(&window));
        for &window in windows {
            if !places.window_ids.contains_key(&(opening, window)) {
                let id = FIRST_PEER_WINDOW_ID.saturating_add(places.next_window_id);
                places.next_window_id = places.next_window_id.saturating_add(1);
                places.window_ids.insert((opening, window), id);
            }
        }
    }

    /// Forgets the numbers of the windows of openings whose presence is no longer kept.
    fn forget_peer_window_ids(&mut self) {
        let places = &mut self.places;
        let presences = &places.presences;
        places
            .window_ids
            .retain(|(opening, _), _| presences.contains_key(opening));
    }

    /// The number this device names `window` of `opening` by; [`u32::MAX`] for one never named, which cannot be, as
    /// every window of a presence kept is named.
    fn peer_window_id(&self, opening: OpeningId, window: u64) -> u32 {
        self.places
            .window_ids
            .get(&(opening, window))
            .copied()
            .unwrap_or(u32::MAX)
    }

    /// The windows of other devices that "Who is here" lists: those of each presence on the device's branch, as
    /// carets are shown (D3061, D3178), with their author's name and colour.
    pub(super) fn peer_people(&self) -> Vec<super::PeerPerson> {
        let branch = self.branch();
        let mut people: Vec<super::PeerPerson> = self
            .places
            .presences
            .iter()
            .filter_map(|(&opening, presence)| Some((opening, presence.read.as_ref()?)))
            .filter(|(_, read)| on_branch(read.branch, branch) && !self.is_out(read.author))
            .flat_map(|(opening, read)| {
                read.windows.iter().map(move |place| super::PeerPerson {
                    id: self.peer_window_id(opening, place.window),
                    name: self.name_of(read.author).unwrap_or_default().to_owned(),
                    colour: shown_colour(read),
                })
            })
            .collect();
        people.sort_by_key(|person| person.id);
        people
    }

    /// Keeps a preview that came on `connection`, if it is news and its claim may still hold: says whether it is.
    fn preview_came(&mut self, connection: ConnectionKey, claim: Dot, number: u64, body: &[u8], now: HostNow) -> bool {
        if claim.opening == self.folder.opening() {
            return false;
        }
        let first_came = match self.places.previews.get(&claim) {
            Some(kept) if kept.number >= number => return false,
            Some(kept) => kept.first_came,
            None => {
                match self.claim_state(claim) {
                    ClaimState::Ended => return false,
                    ClaimState::NotHere | ClaimState::Unread
                        if self.previews_waiting_of(connection) >= PREVIEWS_WAITING =>
                    {
                        return false;
                    }
                    ClaimState::NotHere | ClaimState::Unread | ClaimState::Holds { .. } => {}
                }
                now.wall_seconds
            }
        };
        let (read, typist) = match self.read_preview(claim, number, body) {
            PlaceRead::Never => return false,
            PlaceRead::Forged => return self.is_forged(connection),
            PlaceRead::Unread => (None, None),
            PlaceRead::Read(read, typist) => (Some(read), typist),
        };
        self.places.previews.insert(
            claim,
            PeerPreview {
                number,
                body: body.to_vec(),
                read,
                typist,
                first_came,
                came_on: connection,
            },
        );
        true
    }

    /// How many previews `connection` brought whose claim is not here yet, or can't be told to hold as the document is locked.
    fn previews_waiting_of(&self, connection: ConnectionKey) -> usize {
        self.places
            .previews
            .iter()
            .filter(|&(&claim, preview)| {
                preview.came_on == connection
                    && matches!(self.claim_state(claim), ClaimState::NotHere | ClaimState::Unread)
            })
            .count()
    }

    /// Where the claim `claim` stands here.
    fn claim_state(&self, claim: Dot) -> ClaimState {
        let Some(replica) = self.replica() else {
            return if claim.counter > 0 && self.keeper().locks().contains(claim) {
                ClaimState::Unread
            } else {
                ClaimState::NotHere
            };
        };
        if let Some(held) = self.claims_on_main().into_iter().find(|held| held.id == claim) {
            return ClaimState::Holds { time: held.time };
        }
        if replica.lock_entries().iter().any(|entry| entry.id == claim) {
            ClaimState::Ended
        } else {
            ClaimState::NotHere
        }
    }

    /// Forgets the presence that last came more than [`PRESENCE_KEPT`] ago, and the previews whose claim no longer
    /// holds, is older than the longest session time, or came more than that long ago (D3162, D3164): only the last while the
    /// document is locked.
    pub(super) fn forget_due_places(&mut self, now: HostNow) {
        let now = now.wall_seconds;
        self.places.now = now;
        self.see_claims(now);
        self.places
            .presences
            .retain(|_, presence| now <= presence.came_at + PRESENCE_KEPT);
        self.forget_peer_window_ids();
        let longest = self.lock_times.longest;
        let ended: Vec<Dot> = self
            .places
            .previews
            .iter()
            .filter(|&(&claim, preview)| {
                now >= preview.first_came + longest
                    || self
                        .places
                        .claims_seen
                        .get(&claim)
                        .is_some_and(|&(seen, _)| now >= seen + longest)
                    || match self.claim_state(claim) {
                        ClaimState::Holds { time } => now >= time + longest,
                        ClaimState::Ended => true,
                        ClaimState::NotHere | ClaimState::Unread => false,
                    }
            })
            .map(|(&claim, _)| claim)
            .collect();
        for claim in ended {
            self.places.previews.remove(&claim);
        }
        let places = &mut self.places;
        places.records.retain(|opening, _| {
            let mut claims = places.previews.keys();
            places.presences.contains_key(opening) || claims.any(|claim| claim.opening == *opening)
        });
    }

    /// Keeps when each claim of another device that holds on main was first seen holding, and forgets those that no
    /// longer hold.
    fn see_claims(&mut self, now: u64) {
        if self.signed_in().is_none() {
            // Those seen before stay seen since then.
            return;
        }
        let opening = self.folder.opening();
        let holding: BTreeMap<Dot, u64> = self
            .claims_on_main()
            .into_iter()
            .filter(|claim| claim.id.opening != opening)
            .map(|claim| (claim.id, claim.time))
            .collect();
        let seen = &mut self.places.claims_seen;
        seen.retain(|claim, _| holding.contains_key(claim));
        for (claim, made) in holding {
            seen.entry(claim).or_insert((now, made));
        }
    }

    /// This device's presence, numbered anew, when it changed since it was last sent or is due again; `None` while no
    /// connection is subscribed, or while the device's author is on a branch not started yet, where nobody else can be.
    fn own_presence_to_send(&mut self, now: u64) -> Option<PeerPlace> {
        self.places.now = now;
        if self.places.subscribed.is_empty() {
            return None;
        }
        let Some(body) = self.own_presence_body() else {
            // Nothing to send again until the author is on a branch others can be on.
            self.places.own_presence = None;
            return None;
        };
        let body = body.encode();
        let due = self
            .places
            .own_presence
            .as_ref()
            .is_none_or(|sent| sent.plain != body || now >= sent.at + PRESENCE_RESENT || now < sent.at);
        if !due {
            return None;
        }
        let (number, plain) = (self.take_number(), body);
        let Some(body) = self.sealed_place(SharedPlace::Presence { number }, &plain) else {
            self.places.own_presence = None;
            return None;
        };
        self.places.own_presence = Some(OwnSent {
            number,
            plain,
            body: body.clone(),
            at: now,
        });
        Some(PeerPlace::Presence {
            opening: self.folder.opening(),
            number,
            body,
        })
    }

    /// This device's live session's preview, numbered anew, when it changed since it was last sent; `None` for a
    /// session that claimed nothing, as on an offline branch (D3061).
    fn own_preview_to_send(&mut self, now: u64) -> Option<PeerPlace> {
        let (Some(claim), Some(live)) = (self.live_claim(), self.live_text()) else {
            // Its session ended: a connection that subscribes later is not given its preview.
            self.places.own_preview = None;
            return None;
        };
        let body = PreviewBody {
            after: live.before_stretch,
            char_range: live.stretch.first().copied().zip(live.stretch.last().copied()),
            text: live.locked_text.iter().map(|&(_, character)| character).collect(),
            caret: u32::try_from(live.cursor).unwrap_or(u32::MAX),
        }
        .encode();
        if self
            .places
            .own_preview
            .as_ref()
            .is_some_and(|(sent, own)| *sent == claim && own.plain == body)
        {
            return None;
        }
        let (number, plain) = (self.take_number(), body);
        let what = SharedPlace::Preview {
            claim: claim.counter,
            number,
        };
        let Some(body) = self.sealed_place(what, &plain) else {
            self.places.own_preview = None;
            return None;
        };
        self.places.own_preview = Some((
            claim,
            OwnSent {
                number,
                plain,
                body: body.clone(),
                at: now,
            },
        ));
        Some(PeerPlace::Preview { claim, number, body })
    }

    /// This device's presence: who is signed in, where each window is, and the branch they are on; `None` while the document
    /// is locked, and on a branch not started yet.
    fn own_presence_body(&self) -> Option<PresenceBody> {
        let branch = match self.branch() {
            Branch::Main => PresenceBranch::Main,
            Branch::Id(dot) => PresenceBranch::Started(*dot),
            Branch::From(_) => return None,
        };
        // Somebody who is out could read where they are.
        let author = self.user().filter(|_| self.can_share_places())?;
        Some(PresenceBody {
            author,
            colour: author_colour(author).to_owned(),
            branch,
            windows: self.own_peer_places(self.live_claim()),
        })
    }

    /// The next number of this device's own presence and previews.
    fn take_number(&mut self) -> u64 {
        self.places.next_number += 1;
        self.places.next_number
    }

    /// `place` for every connection subscribed but `but`.
    fn place_to_subscribed(
        &self,
        place: &PeerPlace,
        but: Option<ConnectionKey>,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        self.places
            .subscribed
            .iter()
            .filter(|&&connection| Some(connection) != but)
            .map(|&connection| (connection, ConnectionEvent::Place(place.clone())))
            .collect()
    }
}

/// Where a claim stands on a replica.
enum ClaimState {
    /// It holds, made at `time` on its author's clock.
    Holds { time: u64 },
    /// It is here and holds nothing: released or lost.
    Ended,
    /// It has not come yet.
    NotHere,
    /// It is here, and the document is locked: how it stands can't be told.
    Unread,
}

/// The numbers of the windows that a presence, `read`, places.
fn windows_of(read: Option<&PresenceBody>) -> Vec<u64> {
    read.map_or_default(|read| read.windows.iter().map(|place| place.window).collect())
}

/// The colour `read`'s author is drawn in: the one their presence gives, when it is `#rrggbb`, as D3175 has it;
/// otherwise the one this device picks by their id, as nothing else that came from another device reaches a window's
/// styles.
fn shown_colour(read: &PresenceBody) -> String {
    let colour = read.colour.as_bytes();
    let is_hex = colour.len() == 7 && colour[0] == b'#' && colour[1..].iter().all(u8::is_ascii_hexdigit);
    if is_hex {
        read.colour.clone()
    } else {
        author_colour(read.author).to_owned()
    }
}

/// Whether presence on `theirs` is shown to an author on `ours` (D3061).
fn on_branch(theirs: PresenceBranch, ours: &Branch) -> bool {
    match (theirs, ours) {
        (PresenceBranch::Main, Branch::Main) => true,
        (PresenceBranch::Started(theirs), Branch::Id(ours)) => theirs == *ours,
        _ => false,
    }
}

/// Where each of this device's windows is, as another device is shown it: a caret in the live session goes out as in
/// the preview of its claim, `live_claim` (D3120).
pub(super) fn to_peer_places(
    places: impl IntoIterator<Item = (u64, Option<PresenceCaret>, Option<(Dot, Dot)>)>,
) -> Vec<PeerWindowPlace> {
    places
        .into_iter()
        .map(|(window, caret, selection)| PeerWindowPlace {
            window,
            caret,
            selection,
        })
        .collect()
}

#[cfg(test)]
mod tests;
