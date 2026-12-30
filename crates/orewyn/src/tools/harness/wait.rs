//! Waiting for the instance and the players, with a limit: a run that hangs fails.

use crate::clock;
use std::time::Duration;

/// The longest wait. A reload compiles the plugin inside it, which is slow in a debug build.
const LIMIT: Duration = Duration::from_mins(2);
const POLL: Duration = Duration::from_millis(2);

/// Waits until `done` returns true.
///
/// # Errors
///
/// When it does not within the limit: the text names `what`.
pub async fn until(what: &str, mut done: impl FnMut() -> bool) -> Result<(), String> {
    let wait = async {
        while !done() {
            clock::sleep(POLL).await;
        }
    };
    tokio::time::timeout(LIMIT, wait)
        .await
        .map_err(|_| format!("the harness waited {LIMIT:?} for {what}"))
}
