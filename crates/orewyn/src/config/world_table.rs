//! `[worlds."namespace:name"]`: one persistent world as written, and checked.

use orewyn_shared::world::Preset;
use serde::{Deserialize, Serialize};

mod difficulty;

use crate::config::preset::{self, FlatTable};
use crate::config::settings::ConfigError;
use crate::config::worlds::{bad, valid_world_id};

/// `[worlds."namespace:name"]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct WorldTable {
    /// Where a player appears: x, y, z. Missing: the generator finds it, or `0.5, 64, 0.5`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spawn: Option<[f64; 3]>,
    /// The dimension type: one of [`DIMENSION_TYPES`].
    #[serde(rename = "type")]
    pub dimension: String,
    /// The seed: an integer, or text that is hashed as vanilla does. Empty: random, kept by storage.
    pub seed: String,
    /// The plugin that provides `orewyn:world-gen/api` for this world. Empty: a void world. `orewyn:flat` is the flat world of the core.
    pub generator: String,
    /// The built-in storage of the world. Empty: chunks stay in memory.
    pub storage: String,
    /// The built-in lighting, `vanilla:lighting`. Empty: full sky light and no block light.
    pub lighting: String,
    /// The plugin that provides `orewyn:physics/api`. Empty: moves are trusted.
    pub physics: String,
    /// The plugin that provides `orewyn:mobs/api`, or `vanilla:mobs`. Empty: mobs stand still.
    pub mobs: String,
    /// The storage settings, for example the folder of an Anvil world.
    pub path: String,
    /// The game mode of players in this world: `survival`, `creative`, `adventure` or `spectator`. Empty: players keep their game mode, and new players get `gamemode`.
    #[serde(rename = "game-mode")]
    pub game_mode: String,
    /// `peaceful`, `easy`, `normal` or `hard`. Empty: the difficulty of the saved world, else `easy`. Worlds that share a save should set the same one.
    pub difficulty: String,
    /// Vanilla's hardcore: the difficulty is locked to `hard` and a player who dies respawns as a spectator. An Anvil world whose `level.dat` says so is hardcore without this key, and the key writes it there unless the world is read-only. Worlds that share a save are hardcore together.
    pub hardcore: bool,
    /// Whether the generator places structures (vanilla's `generate-structures`).
    pub structures: bool,
    /// The vanilla world preset of an overworld, which its generator must have: `normal` (or empty), `flat`, `large_biomes`, `amplified` or `single_biome_surface`. A preset other than `normal` that storage holds wins over this key.
    pub preset: String,
    /// The biome of `orewyn:flat` and of the `flat` and `single_biome_surface` presets. Empty: `minecraft:plains`.
    pub biome: String,
    /// The settings of the `flat` preset; `orewyn:flat` takes only its `layers`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flat: Option<FlatTable>,
    /// The stored world is read and never written; changes are lost when the instance stops.
    #[serde(rename = "read-only")]
    pub read_only: bool,
    /// The Nether that the portals of an overworld lead to. Empty: the Nether with the same `storage` and `path`.
    pub nether: String,
    /// The End that the portals of an overworld lead to. Empty: the End with the same `storage` and `path`.
    pub end: String,
}

/// The core's own world generator, of the world of an instance that configures none.
pub const FLAT_GENERATOR: &str = "orewyn:flat";

/// The default dimension type.
pub const OVERWORLD: &str = "minecraft:overworld";
pub(crate) const NETHER: &str = "minecraft:the_nether";
pub(crate) const END: &str = "minecraft:the_end";

/// The dimension types that a world can have.
pub const DIMENSION_TYPES: [&str; 3] = [OVERWORLD, NETHER, END];

/// The game modes that `game-mode` can name.
pub const GAME_MODES: [&str; 4] = ["survival", "creative", "adventure", "spectator"];

/// The difficulties that `difficulty` can name.
pub const DIFFICULTIES: [&str; 4] = ["peaceful", "easy", "normal", "hard"];

/// The spawn point of a world with no `spawn` setting and no generator.
pub const FALLBACK_SPAWN: (f64, f64, f64) = (0.5, 64.0, 0.5);

impl Default for WorldTable {
    fn default() -> Self {
        Self {
            spawn: None,
            dimension: OVERWORLD.to_owned(),
            seed: String::new(),
            generator: String::new(),
            storage: String::new(),
            lighting: String::new(),
            physics: String::new(),
            mobs: String::new(),
            path: String::new(),
            game_mode: String::new(),
            difficulty: String::new(),
            hardcore: false,
            structures: true,
            preset: String::new(),
            biome: String::new(),
            flat: None,
            read_only: false,
            nether: String::new(),
            end: String::new(),
        }
    }
}

impl WorldTable {
    /// The world of a config with none: the flat world of the core, in `worlds/world`.
    #[must_use]
    pub fn fallback() -> Self {
        Self {
            generator: FLAT_GENERATOR.to_owned(),
            storage: "vanilla:anvil".to_owned(),
            lighting: "vanilla:lighting".to_owned(),
            physics: "vanilla:physics".to_owned(),
            mobs: "vanilla:mobs".to_owned(),
            path: "worlds/world".to_owned(),
            ..Self::default()
        }
    }
}

/// One persistent world, checked.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent keys of a world table"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct WorldDef {
    /// The world ID.
    pub id: String,
    /// The spawn point; [`FALLBACK_SPAWN`] when none is set.
    pub spawn: (f64, f64, f64),
    /// Whether the config sets the spawn point. When not, a generator or storage may find one.
    pub spawn_set: bool,
    /// The dimension type.
    pub dimension: String,
    /// The seed as written: an integer, text, or empty for a random one.
    pub seed: String,
    /// The generator plugin, if the world has one.
    pub generator: Option<String>,
    /// The storage plugin, if the world has one.
    pub storage: Option<String>,
    /// The lighting plugin, if the world has one.
    pub lighting: Option<String>,
    /// The physics plugin, if the world checks moves.
    pub physics: Option<String>,
    /// The provider of the mobs, if the world has one.
    pub mobs: Option<String>,
    /// The storage settings.
    pub path: String,
    /// The game mode that the world gives its players, if it sets one.
    pub game_mode: Option<String>,
    /// The difficulty that the config sets, if it sets one.
    pub difficulty: Option<String>,
    /// Whether the config makes the world hardcore.
    pub hardcore: bool,
    /// Whether the generator places structures.
    pub structures: bool,
    /// The overworld preset of the config.
    pub preset: Preset,
    /// Whether the stored world is never written.
    pub read_only: bool,
    /// The Nether that the config links to this overworld, if it names one.
    pub nether: Option<String>,
    /// The End that the config links to this overworld, if it names one.
    pub end: Option<String>,
}

pub(crate) fn plugin_id(
    table: &'static str,
    id: &str,
    key: &str,
    value: &str,
) -> Result<Option<String>, ConfigError> {
    if value.is_empty() {
        return Ok(None);
    }
    if valid_world_id(value) {
        Ok(Some(value.to_owned()))
    } else {
        Err(ConfigError::Value {
            key: table,
            reason: format!(
                "`{id}` has `{key} = \"{value}\"`, which is not a plugin ID (`vendor:name`)"
            ),
        })
    }
}

/// Checks one world table.
pub(crate) fn check(id: String, t: WorldTable) -> Result<WorldDef, ConfigError> {
    if !valid_world_id(&id) {
        return Err(bad(format!("`{id}` is not a world ID (`namespace:name`)")));
    }
    if id.starts_with("minecraft:") {
        return Err(bad(format!(
            "`{id}` uses the reserved namespace `minecraft`"
        )));
    }
    if t.spawn.iter().flatten().any(|v| !v.is_finite()) {
        return Err(bad(format!(
            "`{id}` has a spawn point that is not a number"
        )));
    }
    if !DIMENSION_TYPES.contains(&t.dimension.as_str()) {
        return Err(bad(format!(
            "`{id}` has `type = \"{}\"`; the types are {}",
            t.dimension,
            DIMENSION_TYPES.join(", ")
        )));
    }
    let game_mode = match t.game_mode.as_str() {
        "" => None,
        name if GAME_MODES.contains(&name) => Some(name.to_owned()),
        name => {
            return Err(bad(format!(
                "`{id}` has `game-mode = \"{name}\"`; the modes are {}",
                GAME_MODES.join(", ")
            )));
        }
    };
    let difficulty = difficulty::check(&id, &t.difficulty)?;
    let storage = plugin_id("worlds", &id, "storage", &t.storage)?;
    if storage.is_some() && t.path.is_empty() {
        return Err(bad(format!("`{id}` has a `storage` but no `path` to open")));
    }
    let preset = preset::of_world(&t.generator, &t.preset, &t.biome, t.flat.as_ref())
        .map_err(|e| bad(format!("`{id}`: {e}")))?;
    if preset != Preset::Normal && t.generator.is_empty() {
        return Err(bad(format!(
            "`{id}` has a `preset`, which needs a `generator` that has it"
        )));
    }
    let spawn = t.spawn.map_or(FALLBACK_SPAWN, |s| (s[0], s[1], s[2]));
    Ok(WorldDef {
        generator: plugin_id("worlds", &id, "generator", &t.generator)?,
        lighting: plugin_id("worlds", &id, "lighting", &t.lighting)?,
        physics: plugin_id("worlds", &id, "physics", &t.physics)?,
        mobs: plugin_id("worlds", &id, "mobs", &t.mobs)?,
        spawn_set: t.spawn.is_some(),
        dimension: t.dimension,
        seed: t.seed,
        path: t.path,
        structures: t.structures,
        preset,
        read_only: t.read_only,
        nether: (!t.nether.is_empty()).then_some(t.nether),
        end: (!t.end.is_empty()).then_some(t.end),
        storage,
        spawn,
        game_mode,
        difficulty,
        hardcore: t.hardcore,
        id,
    })
}
