//! Where the game rules of a world are kept.

use std::fmt::Debug;
use std::io;
use std::sync::Arc;

use orewyn_world::game_rules::GameRules;

/// The file that keeps the game rules of a save.
pub trait SavedRules: Debug + Send + Sync {
    /// The saved rules, or `None` for a save that has none.
    ///
    /// # Errors
    ///
    /// The file exists and cannot be read.
    fn read(&self) -> io::Result<Option<GameRules>>;

    /// Keeps the rules. A read-only save is left alone.
    ///
    /// # Errors
    ///
    /// The file cannot be read or written.
    fn write(&self, rules: &GameRules) -> io::Result<()>;
}

/// The game rules that a world follows. Worlds of one save share them.
#[derive(Debug, Clone)]
pub struct RulesSlot {
    /// The same for the worlds that share the rules.
    pub id: String,
    /// Where they are kept.
    pub saved: Arc<dyn SavedRules>,
}
