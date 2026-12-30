//! Waiting until the instance has handled what a player sent.

use orewyn::tools::testclient::{Seen, TestClient};

use super::inventory::Player;
use super::worlds::seen_until;

/// What a player was told that says how far the instance got with what it sent.
#[derive(Default)]
pub struct Heard {
    /// The game mode that the player was last switched to.
    pub mode: Option<u8>,
    /// The pages of each written book that opened.
    pub written: Vec<Vec<String>>,
    /// Every statistic that arrived, in order: an answer holds only what changed.
    pub statistics: Vec<(i32, i32, i32)>,
    /// How many answers with statistics arrived.
    answers: u32,
}

impl Heard {
    pub(super) fn hear(&mut self, event: Seen) {
        match event {
            Seen::GameMode(mode) => self.mode = Some(mode),
            Seen::WrittenBook(pages) => self.written.push(pages),
            Seen::Statistics(changed) => {
                self.statistics.extend(changed);
                self.answers += 1;
            }
            _ => {}
        }
    }
}

impl Player {
    /// Waits until the instance has handled all that the client sent before this, and what
    /// that changed has arrived. It asks for the statistics twice: the second answer comes
    /// after what the tick of the first one sends. Returns the chat messages of the wait.
    pub async fn synced(&mut self) -> Vec<String> {
        let mut said = Vec::new();
        for _ in 0..2 {
            let before = self.heard.answers;
            self.client.request_statistics().await.unwrap();
            said.extend(self.until_said(|p, _| p.heard.answers > before).await);
        }
        said
    }
}

/// [`Player::synced`] for a test that reads what arrives itself: returns all of it.
pub async fn synced(client: &mut TestClient) -> Vec<Seen> {
    let mut got = Vec::new();
    for _ in 0..2 {
        client.request_statistics().await.unwrap();
        let answered = |s: &Seen| matches!(s, Seen::Statistics(_));
        got.extend(seen_until(client, |_, got| got.iter().any(answered)).await);
    }
    got
}
