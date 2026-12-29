//! Waits for what the instance answers to a click.

use std::time::Instant;

use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::inventory::Player;
use super::movement::PATIENCE;

impl Player {
    /// Takes in what arrives until `done` holds for the player and what it was told
    /// meanwhile. Returns those chat messages.
    pub async fn until_said(&mut self, done: impl Fn(&Self, &[String]) -> bool) -> Vec<String> {
        let deadline = Instant::now() + PATIENCE;
        let mut said = Vec::new();
        while !done(self, &said) {
            let late = Instant::now() >= deadline;
            assert!(
                !late,
                "{said:?} {:?} {:?} {:#?}",
                self.own,
                self.open,
                super::logs::lines()
            );
            said.extend(self.wait(100).await);
        }
        said
    }

    /// Clicks, and waits for the contents that the instance sends after every click, also
    /// one that changes nothing. What is still on its way from before counts too, so the
    /// test must have seen that. Returns the chat messages of the wait.
    pub async fn click_shown(
        &mut self,
        window: i32,
        slot: i16,
        button: i8,
        input: ContainerInput,
    ) -> Vec<String> {
        // Forgotten, so that only contents that arrive now show.
        if window == 0 {
            self.own.size = 0;
        } else {
            self.open = None;
        }
        self.click(window, slot, button, input).await;
        self.until_said(|p, _| {
            if window == 0 {
                p.own.size > 0
            } else {
                p.open.is_some()
            }
        })
        .await
    }
}
