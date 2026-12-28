//! What each of two devices exports (E18.10): what its own window shows, on its own branch and while the other types.

#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use claudia_server::host::{ConnectionEvent, HostNow};

use crate::pair::{Pair, Who};

/// The first paragraph that `who` would export.
fn exported(pair: &mut Pair, who: Who) -> String {
    let window = pair.side(who).window;
    let text = pair.side(who).host().text_to_export(window).unwrap();
    text.paragraphs()[0].text().to_owned()
}

/// "Ana and Cem have each written while they were apart": each exports only their own words, as each sees them.
#[test]
fn each_exports_their_own_words_after_both_wrote_apart() {
    let mut pair = Pair::met("export-apart", &["Come along."]);
    for who in [Who::Ana, Who::Ben] {
        pair.grace_over(who);
    }
    pair.types_after(Who::Ana, "along.", " By train.");
    pair.types_after(Who::Ben, "along.", " By car.");
    pair.link();
    assert_eq!(exported(&mut pair, Who::Ana), "Come along. By train.");
    assert_eq!(exported(&mut pair, Who::Ben), "Come along. By car.");
}

/// Must not break: E18.10. The key risk of laying others' typing over the text: words are in the file twice. The result of Ben's
/// lock session comes before the release of his claim, so for a moment Ana's device has his words and their preview.
#[test]
fn must_not_break_words_whose_lock_session_just_ended_are_exported_once() {
    let mut pair = Pair::new("export-result", &["Meet me at noon."]);
    pair.link();
    pair.share_presence();
    // At the end of the words he holds: what he types is then beside those that his preview replaces.
    pair.types_live(Who::Ben, "noon.", " Sharp!");
    assert_eq!(exported(&mut pair, Who::Ana), "Meet me at noon. Sharp!");
    let later = HostNow {
        wall_seconds: pair.now + 3,
    };
    let ended = pair.ben.host().tick(later);
    let steps = ended.connections.iter().filter_map(|(_, event)| match event {
        ConnectionEvent::Steps(steps) => Some(steps),
        _ => None,
    });
    let steps: Vec<_> = steps.flatten().cloned().collect();
    assert_eq!(steps.len(), 1, "his result, and the release is still on its way");
    let _ = pair.ana.host().receive(None, &steps[0], later).unwrap();
    assert_eq!(exported(&mut pair, Who::Ana), "Meet me at noon. Sharp!");
    // The next words he types there are shown again, as they come.
    pair.link_until_caught_up();
    pair.now += 3;
    pair.types_live(Who::Ben, "Sharp!", " Bring bread.");
    pair.share_presence();
    assert_eq!(exported(&mut pair, Who::Ana), "Meet me at noon. Sharp! Bring bread.");
}
