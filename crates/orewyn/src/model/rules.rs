//! Where the game rules and the world border of a world are kept.

use std::fmt::Debug;
use std::io;
use std::sync::Arc;

use orewyn_shared::world::border::Border;
use orewyn_shared::world::game_rules::GameRules;
use orewyn_shared::world::weather::Weather;

use crate::model::{Difficulty, GameMode};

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

    /// The saved difficulty of the save, or `None` for a save that has none.
    ///
    /// # Errors
    ///
    /// The file exists and cannot be read.
    fn difficulty(&self) -> io::Result<Option<Difficulty>>;

    /// Keeps the difficulty. A read-only save is left alone.
    ///
    /// # Errors
    ///
    /// The file cannot be read or written.
    fn set_difficulty(&self, difficulty: Difficulty) -> io::Result<()>;

    /// The game mode that a command or a plugin set for new players, or `None` if
    /// none did.
    ///
    /// # Errors
    ///
    /// The file exists and cannot be read.
    fn default_game_mode(&self) -> io::Result<Option<GameMode>>;

    /// Keeps the game mode of new players. A read-only save is left alone.
    ///
    /// # Errors
    ///
    /// The file cannot be read or written.
    fn set_default_game_mode(&self, mode: GameMode) -> io::Result<()>;
}

/// The game rules that a world follows. Worlds of one save share them.
#[derive(Debug, Clone)]
pub struct RulesSlot {
    /// The same for the worlds that share the rules.
    pub id: String,
    /// Where they are kept.
    pub saved: Arc<dyn SavedRules>,
}

/// The file that keeps the world border of a dimension.
pub trait SavedBorder: Debug + Send + Sync {
    /// The saved border, or `None` for a dimension that has none.
    ///
    /// # Errors
    ///
    /// The file exists and cannot be read.
    fn read(&self) -> io::Result<Option<Border>>;

    /// Keeps the border. A read-only save is left alone.
    ///
    /// # Errors
    ///
    /// The file cannot be read or written.
    fn write(&self, border: &Border) -> io::Result<()>;
}

/// The world border that a world has. Worlds of one dimension of a save share it.
#[derive(Debug, Clone)]
pub struct BorderSlot {
    /// The same for the worlds that share the border.
    pub id: String,
    /// Where it is kept.
    pub saved: Arc<dyn SavedBorder>,
}

/// The file that keeps the weather of a save.
pub trait SavedWeather: Debug + Send + Sync {
    /// The saved weather, or `None` for a save that has none.
    ///
    /// # Errors
    ///
    /// The file exists and cannot be read.
    fn read(&self) -> io::Result<Option<Weather>>;

    /// Keeps the weather. A read-only save is left alone.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    fn write(&self, weather: &Weather) -> io::Result<()>;
}

/// The weather that a world follows. Worlds of one save share it.
#[derive(Debug, Clone)]
pub struct WeatherSlot {
    /// The same for the worlds that share the weather.
    pub id: String,
    /// Where it is kept.
    pub saved: Arc<dyn SavedWeather>,
}
