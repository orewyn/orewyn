//! The saved settings of a monster spawner, under vanilla's keys.

/// What one spawn of a spawner makes: vanilla's `SpawnData`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnEntry {
    /// The entity type, with its namespace.
    pub kind: Option<String>,
    /// `custom_spawn_rules`: the block and sky light that the place may have, which replace
    /// the rules of the mob.
    pub light: Option<[(u8, u8); 2]>,
    /// The entity NBT, where it holds more than the type.
    pub entity: Option<Vec<u8>>,
    /// The whole `SpawnData`, to write back.
    pub data: Vec<u8>,
}

/// What a spawner's block entity says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnerSettings {
    /// The ticks until it spawns; -1 draws a new delay at once.
    pub delay: i32,
    /// The shortest delay that it draws.
    pub min_delay: i32,
    /// The longest delay that it draws.
    pub max_delay: i32,
    /// The mobs that it tries to spawn at once.
    pub count: i32,
    /// The mobs of the type near it at which it waits.
    pub max_nearby: i32,
    /// The distance to a player within which it works.
    pub player_range: i32,
    /// The distance from it within which its mobs appear.
    pub range: i32,
    /// What it spawns next.
    pub next: Option<SpawnEntry>,
    /// What it draws the next from, with their weights.
    pub potentials: Vec<(u32, SpawnEntry)>,
}

/// Reading and writing what a spawner holds.
pub trait SpawnerFormat {
    /// The settings of the block entity of a spawner, with vanilla's defaults.
    fn spawner(&self, nbt: &[u8]) -> SpawnerSettings;

    /// The block entity with a new delay and, where given, what it spawns next.
    fn with_spawn(&self, nbt: &[u8], delay: i32, next: Option<&SpawnEntry>) -> Vec<u8>;

    /// The block entity after a spawn egg of `kind` was used on it.
    fn with_spawner_mob(&self, nbt: &[u8], kind: &str) -> Vec<u8>;
}
