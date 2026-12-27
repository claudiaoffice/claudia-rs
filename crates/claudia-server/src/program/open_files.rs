//! How many files and connections the system lets this program have open at once (D3213). On Unix each connection takes one of
//! them, and so does each document; macOS often starts a program with 256. On Windows, connections are not counted among them.

/// As many as the program asks for: enough for the connections of [`ListenerCaps`](crate::connection::ListenerCaps) and
/// what it dials itself, and below what macOS takes at most.
#[cfg(unix)]
const WANTED: u64 = 4096;

/// Asks the system for [`WANTED`] open files, or as many as it allows, and never lowers what there is: how many this program may
/// have; `None` when the system does not say.
#[cfg(unix)]
pub(super) fn raise() -> Option<usize> {
    use nix::sys::resource::{Resource, getrlimit, setrlimit};

    let (now, at_most) = getrlimit(Resource::RLIMIT_NOFILE).ok()?;
    let wanted = wanted(now, at_most);
    let raised = wanted == now || setrlimit(Resource::RLIMIT_NOFILE, wanted, at_most).is_ok();
    Some(usize::try_from(if raised { wanted } else { now }).unwrap_or(usize::MAX))
}

/// On Windows, no such limit is on connections.
#[cfg(not(unix))]
pub(super) fn raise() -> Option<usize> {
    None
}

/// What to ask for where `now` may be open and the system allows `at_most`.
#[cfg(unix)]
fn wanted(now: u64, at_most: u64) -> u64 {
    now.max(WANTED.min(at_most))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn more_is_asked_for_up_to_what_the_system_allows_and_never_less() {
        assert_eq!(wanted(256, u64::MAX), 4096);
        assert_eq!(wanted(256, 1024), 1024);
        assert_eq!(wanted(10_000, 20_000), 10_000);
    }
}
