//! A sound that a plugin plays or stops
//! ([ADR-0338](../../../../docs/adr/ADR-0338-plugin-sounds.md)).

use uuid::Uuid;

/// The longest name of a sound, in bytes, with its namespace.
pub const MAX_SOUND_NAME: usize = 256;

/// The volume slider a sound is under, in the client's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SoundCategory {
    /// Master.
    Master,
    /// Music.
    Music,
    /// Jukeboxes and note blocks.
    Record,
    /// Weather.
    Weather,
    /// Blocks.
    Block,
    /// Hostile creatures.
    Hostile,
    /// Friendly creatures.
    Neutral,
    /// Players.
    Player,
    /// Ambient and environment.
    Ambient,
    /// Voice and speech.
    Voice,
    /// The interface.
    Ui,
}

impl SoundCategory {
    /// The category with vanilla's name for it, as `/playsound` takes it.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "master" => Self::Master,
            "music" => Self::Music,
            "record" => Self::Record,
            "weather" => Self::Weather,
            "block" => Self::Block,
            "hostile" => Self::Hostile,
            "neutral" => Self::Neutral,
            "player" => Self::Player,
            "ambient" => Self::Ambient,
            "voice" => Self::Voice,
            "ui" => Self::Ui,
            _ => return None,
        })
    }
}

/// Whether `name` is `namespace:path` or a bare path that a client accepts, of at most
/// [`MAX_SOUND_NAME`] bytes.
#[must_use]
pub fn is_sound_name(name: &str) -> bool {
    let (namespace, path) = name.split_once(':').unwrap_or(("minecraft", name));
    let part = |b: u8| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.');
    name.len() <= MAX_SOUND_NAME
        && !path.is_empty()
        && namespace.bytes().all(part)
        && path.bytes().all(|b| part(b) || b == b'/')
}

/// Which sounds stop: those of a name, of a category, both or all.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StoppedSound {
    /// The sound, or every one.
    pub name: Option<String>,
    /// The category, or every one.
    pub category: Option<SoundCategory>,
}

/// A sound by its name: a vanilla one or one of a resource pack.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NamedSound {
    /// `namespace:path`, or a bare path of vanilla.
    pub name: String,
    /// Its volume slider.
    pub category: SoundCategory,
    /// How loud; above 1 it also carries farther.
    pub volume: f32,
    /// How high.
    pub pitch: f32,
    /// Picks among the variants of the sound.
    pub seed: i64,
}

/// Where a sound comes from.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SoundFrom {
    /// A place.
    Place([f64; 3]),
    /// A player or an NPC, which the sound follows.
    Entity(Uuid),
}
