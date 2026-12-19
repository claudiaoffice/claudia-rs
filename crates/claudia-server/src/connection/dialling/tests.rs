use super::*;

#[test]
fn a_dialler_dials_again_at_once_after_a_connection_that_broke_or_was_dropped_or_stopped() {
    for ended in [
        Ended::Broken,
        Ended::Dropped,
        Ended::Closed(ClosingReason::Quiet),
        Ended::ClosedByOther(ClosingReason::Stopping),
        Ended::ClosedByOther(ClosingReason::Twice),
        Ended::ClosedByOther(ClosingReason::Unknown(77)),
    ] {
        assert_eq!(wait_after(ended, 0), Some(Duration::ZERO), "{ended:?}");
        assert_eq!(wait_after(ended, u64::MAX), Some(DIAL_AT_ONCE_WITHIN), "{ended:?}");
    }
}

#[test]
fn a_dialler_waits_30_seconds_after_a_closing_that_will_not_change_soon() {
    for reason in [
        ClosingReason::Limit,
        ClosingReason::Malformed,
        ClosingReason::NotHere,
        ClosingReason::StepFormat,
        ClosingReason::Version,
    ] {
        assert_eq!(wait_after(Ended::Closed(reason), 0), Some(WAIT_AFTER_REFUSAL));
        assert_eq!(wait_after(Ended::ClosedByOther(reason), 0), Some(WAIT_AFTER_REFUSAL));
    }
}

#[test]
fn a_dialler_that_reached_itself_dials_that_address_no_more() {
    assert_eq!(wait_after(Ended::Closed(ClosingReason::ReachedItself), 0), None);
    assert_eq!(wait_after(Ended::ClosedByOther(ClosingReason::ReachedItself), 0), None);
}

#[test]
fn after_a_failed_attempt_a_dialler_waits_a_second_a_quarter_either_way() {
    assert_eq!(again(0), Duration::from_millis(750));
    assert_eq!(again(u64::MAX / 2), Duration::from_secs(1));
    assert_eq!(again(u64::MAX), Duration::from_millis(1250));
}
