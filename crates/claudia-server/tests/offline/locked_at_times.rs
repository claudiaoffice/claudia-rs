//! While Ana is away her document is locked, and only kept (D3267). As she signs in again she finds what she would have found
//! had it been open all along: the text, who wrote beside her, and which claims were let go.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_core::replication::LockKind;
use claudia_core::storage::SealedLock;
use claudia_server::host::Have;
use claudia_server::program::PlaceBranch;
use proptest::prelude::*;

use crate::pair::{Pair, Who};

/// Far enough apart that nobody holds words of the other's.
const PARAGRAPHS: [&str; 3] = [
    "Ana writes here",
    "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen",
    "Ben writes there",
];

/// What happens next.
#[derive(Debug, Clone, Copy)]
enum Act {
    AnaTypes,
    BenTypes,
    /// He is in the middle of it as the next thing happens.
    BenGoesOnTyping,
    /// The devices meet, or part for so long that they are apart.
    MeetOrPart,
    /// Ana goes away, or is back.
    AwayOrBack,
    /// Her device is started again, also while she is away.
    Restart,
    /// She removes the last place that has the document.
    NoPlaceLeft,
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        3 => Just(Act::AnaTypes),
        3 => Just(Act::BenTypes),
        1 => Just(Act::BenGoesOnTyping),
        4 => Just(Act::MeetOrPart),
        4 => Just(Act::AwayOrBack),
        1 => Just(Act::Restart),
        1 => Just(Act::NoPlaceLeft),
    ]
}

/// Ana and Ben, who has a copy of her file, as `acts` leave them.
#[expect(clippy::struct_excessive_bools, reason = "how things stand, each asked alone")]
struct Story {
    pair: Pair,
    /// Whether her document is locked while she is away.
    locks: bool,
    is_away: bool,
    /// Whether she wrote on a branch of her own since the devices last met: what becomes of it is decided as she is back, so
    /// she doesn't go away then.
    wrote_apart: bool,
    /// Whether the document met another device, and that was not its last place.
    has_met: bool,
    ben_types: bool,
}

impl Story {
    fn of(test: &str, acts: &[Act], locks: bool) -> Self {
        let mut pair = Pair::new(&format!("at-times-{test}-{locks}"), &PARAGRAPHS);
        pair.ben_copies_anas_file();
        pair.grace_over(Who::Ben);
        let mut story = Self {
            pair,
            locks,
            is_away: false,
            wrote_apart: false,
            has_met: false,
            ben_types: false,
        };
        for (number, act) in acts.iter().enumerate() {
            story.act(number, *act);
        }
        if story.is_away {
            story.act(acts.len(), Act::AwayOrBack);
        }
        if !story.pair.is_linked() {
            story.act(acts.len(), Act::MeetOrPart);
        }
        story.pair.tick(3);
        story
    }

    fn act(&mut self, number: usize, act: Act) {
        match act {
            Act::AnaTypes if !self.is_away => {
                self.pair.types_after(Who::Ana, "Ana", &format!(" a{number}"));
                self.ben_types = false;
                self.wrote_apart |= self.has_met && !self.pair.is_linked();
            }
            Act::BenTypes => {
                self.pair.types_after(Who::Ben, "Ben", &format!(" b{number}"));
                self.ben_types = false;
            }
            Act::BenGoesOnTyping if !self.ben_types => {
                self.pair.types_live(Who::Ben, "Ben", &format!(" b{number}"));
                self.ben_types = true;
            }
            Act::MeetOrPart if self.pair.is_linked() => {
                self.pair.unlink();
                self.are_apart();
            }
            Act::MeetOrPart => {
                self.pair.link();
                self.has_met = true;
                self.wrote_apart = false;
                self.ben_types = false;
            }
            Act::AwayOrBack if self.is_away => {
                if self.locks {
                    self.pair.signs_in(Who::Ana);
                }
                self.is_away = false;
                self.are_apart();
            }
            Act::AwayOrBack if !self.wrote_apart => {
                if self.locks {
                    self.pair.locks(Who::Ana);
                }
                self.is_away = true;
            }
            Act::Restart if !self.pair.is_linked() => {
                if self.is_away && self.locks {
                    self.pair.start_again_locked(Who::Ana);
                } else {
                    self.pair.kill_and_start_again(Who::Ana);
                }
                self.are_apart();
            }
            Act::NoPlaceLeft if !self.pair.is_linked() => {
                self.pair.no_place_left(Who::Ana);
                self.has_met = false;
                self.wrote_apart = false;
            }
            _ => {}
        }
    }

    fn are_apart(&mut self) {
        if !self.pair.is_linked() {
            self.pair.grace_over(Who::Ana);
            self.pair.grace_over(Who::Ben);
        }
    }

    /// What Ana finds, but for ids, which are drawn anew in every story.
    fn found(&mut self) -> impl PartialEq + std::fmt::Debug + use<> {
        let texts = [Who::Ana, Who::Ben].map(|who| self.pair.text(who));
        let others = self.pair.ana.host().branches().others;
        let mut others: Vec<_> = (others.into_iter())
            .map(|other| (other.author_name, other.on_main, other.together))
            .collect();
        others.sort();
        let on_main = self.pair.ana.place().branch == PlaceBranch::Main;
        let (locks, _) = self.pair.ana.host().lock_catch_up(&Have::default()).unwrap();
        let entries = locks.iter().flat_map(|part| &part.entries).map(SealedLock::unseal);
        let (mut claims, mut releases) = (Vec::new(), Vec::new());
        for entry in entries {
            let entry = entry.unwrap();
            match entry.kind {
                LockKind::Claim { .. } => claims.push(entry.id),
                LockKind::Release { claim } => releases.push(claim),
            }
        }
        claims.retain(|claim| !releases.contains(claim));
        let met = self.pair.ana.met();
        assert!(
            met.let_go_up_to.lasts().next().is_none() && met.together_once.is_none(),
            "{met:?}"
        );
        // Not how many releases there are: Ben's own may have come before she was back, and hers would be one more.
        (texts, others, on_main, claims.len())
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 4, ..ProptestConfig::default() })]

    /// Must not break: E18.9. The key risk of keeping a document unread: what came while she was away is judged another way as
    /// she is back, and she isn't told of somebody's text, or it is mixed into hers.
    #[test]
    fn must_not_break_she_finds_what_she_would_have_found_had_the_document_been_open_all_along(
        acts in prop::collection::vec(act(), 1..14),
    ) {
        let found = Story::of("found", &acts, true).found();
        let would_have = Story::of("would-have", &acts, false).found();
        prop_assert_eq!(found, would_have);
    }
}
