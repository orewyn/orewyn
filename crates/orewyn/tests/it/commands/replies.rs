//! Waits of the command tests for what a plugin answers and what the access lists say.

use orewyn::tools::testclient::{Seen, TestClient};
use tokio::time::Instant;

use crate::common;
use common::answers::{answered, seen_until};
use common::lists::Lists;
use common::movement::PATIENCE;

/// Runs a plugin's command and returns what the client sees of it. A plugin hears a command a
/// tick later, so its answer is waited for until `done`, with what else came by then.
pub async fn reply_until(
    client: &mut TestClient,
    line: &str,
    done: impl Fn(&[Seen]) -> bool,
) -> Vec<Seen> {
    client.command(line).await.unwrap();
    let mut got = seen_until(client, done).await;
    let mut rest = answered(client, "no-such-command").await;
    // The last is the refusal of that command.
    rest.pop();
    got.extend(rest);
    got
}

/// [`reply_until`] the first message.
pub async fn reply(client: &mut TestClient, line: &str) -> Vec<Seen> {
    let said = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Message(_)));
    reply_until(client, line, said).await
}

/// The list `file` once `done` holds for it: a list may be written after the answer.
pub async fn list_when(lists: &Lists, file: &str, done: impl Fn(&str) -> bool) -> String {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let text = lists.read(file);
        if done(&text) {
            return text;
        }
        assert!(Instant::now() < deadline, "{file}: {text}");
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}
