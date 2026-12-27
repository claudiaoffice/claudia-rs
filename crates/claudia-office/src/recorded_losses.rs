//! The losses of an import as its document keeps them (D3247): JSON, in which a later version may add fields, kinds,
//! effects and spots, and this one still reads the rest.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Loss, LossEffect, LossKind, LossReport, LossSpot};

/// The most bytes of recorded losses that are read: far more than any version writes, and little enough that a dishonest
/// device costs nobody anything.
const READ_LIMIT: usize = 64 * 1024;

/// What this build reads of the losses an import recorded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordedLosses {
    /// The losses of kinds this build knows.
    pub report: LossReport,
    /// Those a newer claudia recorded, whose kind or effect this build does not know, as they were recorded.
    pub newer: Vec<NewerLoss>,
    /// Whether a line could not be read at all, so that more was lost than is told here.
    pub incomplete: bool,
}

/// A loss whose kind or effect only a newer claudia knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewerLoss {
    /// What it is about; `None` when this build does not know the kind.
    pub kind: Option<LossKind>,
    /// Whether it is gone or changed; `None` when this build does not know the effect.
    pub effect: Option<LossEffect>,
    /// How many there were.
    pub count: NonZeroU32,
}

/// The whole, as it is written. An object, not a list, so that it can get fields.
#[derive(Serialize)]
struct WrittenLosses<'a> {
    losses: Vec<WrittenLoss<'a>>,
}

#[derive(Serialize)]
struct WrittenLoss<'a> {
    kind: &'static str,
    effect: &'static str,
    count: NonZeroU32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    spots: Vec<LossSpot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    details: Vec<&'a str>,
}

/// The whole, as it is read: each line by itself, so that one that cannot be read spoils no other.
#[derive(Deserialize)]
struct ReadLosses {
    losses: Vec<Value>,
}

#[derive(Deserialize)]
struct ReadLoss {
    kind: String,
    effect: String,
    count: NonZeroU32,
    #[serde(default)]
    spots: Vec<Value>,
    #[serde(default)]
    details: Vec<Value>,
}

/// `report` as a document keeps it.
pub(crate) fn write(report: &LossReport) -> Vec<u8> {
    let losses = report
        .losses()
        .map(|loss| WrittenLoss {
            kind: loss.kind().code(),
            effect: loss.effect().code(),
            count: loss.count(),
            spots: loss.spots().collect(),
            details: loss.details().collect(),
        })
        .collect();
    #[expect(
        clippy::expect_used,
        reason = "texts, numbers and lists of them always write as JSON, into memory"
    )]
    serde_json::to_vec(&WrittenLosses { losses }).expect("losses write as JSON")
}

/// The losses in `bytes`, which any version of claudia, or a dishonest device, wrote; `None` when they are no losses at
/// all.
pub(crate) fn read(bytes: &[u8]) -> Option<RecordedLosses> {
    if bytes.len() > READ_LIMIT {
        return None;
    }
    let written: ReadLosses = serde_json::from_slice(bytes).ok()?;
    let mut recorded = RecordedLosses::default();
    for line in written.losses {
        match serde_json::from_value(line) {
            Ok(line) => recorded.take(line),
            Err(_) => recorded.incomplete = true,
        }
    }
    Some(recorded)
}

impl RecordedLosses {
    /// Takes in the line `read`. A spot or a detail this build does not know is passed over: the
    /// count still says how many.
    fn take(&mut self, read: ReadLoss) {
        let kind = LossKind::of_code(&read.kind);
        let effect = LossEffect::of_code(&read.effect);
        let (Some(known_kind), Some(known_effect)) = (kind, effect) else {
            let count = read.count;
            self.newer.push(NewerLoss { kind, effect, count });
            return;
        };
        let spots = read
            .spots
            .into_iter()
            .filter_map(|spot| serde_json::from_value(spot).ok());
        let loss = spots.fold(Loss::new(known_kind, known_effect).times(read.count), Loss::at);
        let details = read.details.iter().filter_map(Value::as_str);
        self.report.add(details.fold(loss, Loss::detailed));
    }
}
