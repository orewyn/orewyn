//! Who is online on which game instance, and what one of them has for others:
//! chat and private messages.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::broadcast;

use super::messages::FromService;
use crate::model::{Text, Whisper};

/// The chat lines and private messages that a link can fall behind by before
/// it misses some.
const WAITING: usize = 256;

/// Which game instances a message is for.
#[derive(Debug, Clone)]
pub(super) enum To {
    /// Every one but the one that said it.
    AllBut(String),
    /// This one.
    Only(String),
}

impl To {
    pub(super) fn includes(&self, game: &str) -> bool {
        match self {
            Self::AllBut(sender) => sender != game,
            Self::Only(target) => target == game,
        }
    }
}

/// What the links share to reach each other's players.
#[derive(Clone)]
pub(super) struct Peers {
    said: broadcast::Sender<(To, FromService)>,
    /// The names of the players of each linked game instance.
    online: Arc<Mutex<BTreeMap<String, Vec<String>>>>,
}

impl Peers {
    pub(super) fn new() -> Self {
        let said = broadcast::channel(WAITING).0;
        let online = Arc::default();
        Self { said, online }
    }

    pub(super) fn subscribe(&self) -> broadcast::Receiver<(To, FromService)> {
        self.said.subscribe()
    }

    /// Passes a chat line on to every other game instance.
    pub(super) fn chat(&self, from: &str, line: Text) {
        // No other link listens: nobody is there to read it.
        let others = To::AllBut(from.to_owned());
        let _ = self.said.send((others, FromService::Chat { line }));
    }

    /// Passes a private message on to the game instance that has its player,
    /// other than `from`, and says whether there is one.
    pub(super) fn whisper(&self, from: &str, mut whisper: Whisper) -> FromService {
        let holder = self
            .online()
            .iter()
            .filter(|(game, _)| *game != from)
            .find_map(|(game, names)| {
                let named = |n: &&String| n.eq_ignore_ascii_case(&whisper.to);
                Some((game.clone(), names.iter().find(named)?.clone()))
            });
        let found = holder.is_some_and(|(game, name)| {
            // As the player is called there.
            whisper.to = name;
            let message = FromService::Whisper(whisper.clone());
            self.said.send((To::Only(game), message)).is_ok()
        });
        FromService::Whispered { whisper, found }
    }

    /// Replaces the names of the players of `game`.
    pub(super) fn players(&self, game: &str, names: Vec<String>) {
        self.online().insert(game.to_owned(), names);
    }

    /// Forgets the players of a game instance whose last link ended.
    pub(super) fn gone(&self, game: &str) {
        self.online().remove(game);
    }

    fn online(&self) -> MutexGuard<'_, BTreeMap<String, Vec<String>>> {
        self.online.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
