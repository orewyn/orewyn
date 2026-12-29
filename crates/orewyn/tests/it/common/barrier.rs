//! Waiting until the instance has handled what a player sent.

use orewyn::tools::testclient::Seen;

use super::inventory::Player;

/// What a player was told that says how far the instance got with what it sent.
#[derive(Default)]
pub struct Heard {
    /// The game mode that the player was last switched to.
    pub mode: Option<u8>,
    /// The pages of each written book that opened.
    pub written: Vec<Vec<String>>,
    /// How many answers with statistics arrived.
    statistics: u32,
}

impl Heard {
    pub(super) fn hear(&mut self, event: Seen) {
        match event {
            Seen::GameMode(mode) => self.mode = Some(mode),
            Seen::WrittenBook(pages) => self.written.push(pages),
            Seen::Statistics(_) => self.statistics += 1,
            _ => {}
        }
    }
}

impl Player {
    /// Waits until the instance has handled all that the client sent before this, and what
    /// that changed has arrived. It asks for the statistics twice: the second answer comes
    /// after what the tick of the first one sends.
    pub async fn synced(&mut self) {
        for _ in 0..2 {
            let before = self.heard.statistics;
            self.client.request_statistics().await.unwrap();
            self.until(|p| p.heard.statistics > before).await;
        }
    }
}
