//! The scenario: the inputs of a run, and nothing else.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::tools::harness::clock::STEP_TICKS;

use crate::tools::testclient::protocol::generated::types::BlockFace as Face;

/// What a scripted player does.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The player stands at a position (a movement packet).
    MoveTo(f64, f64, f64),
    /// The player reads the block at a position from the chunks that the instance sent. The log
    /// gets a `block` observation, `x,y,z name[properties]`, or `unloaded` when the player never
    /// received that chunk. Use
    /// [`Scenario::observe_block`](crate::tools::harness::Scenario::observe_block).
    ObserveBlock(i32, i32, i32),
    /// The player reads the block entity at a position, as its client holds it: what a chunk
    /// or an update told it. The log gets a `block-entity` observation,
    /// `x,y,z type data` (the type without `minecraft:`), `x,y,z none` when the player was told of none, or `unloaded`. Use
    /// [`Scenario::observe_block_entity`](crate::tools::harness::Scenario::observe_block_entity).
    ObserveBlockEntity(i32, i32, i32),
    /// The player left-clicks a slot of the screen it has open: a menu, a container or a
    /// trade screen.
    ClickMenu(i16),
    /// The player types in the text field of the anvil menu it has open.
    TypeInMenu(String),
    /// The player closes the menu it has open.
    CloseMenu,
    /// The player presses a button (0 first) of the screen it has open, such as an offer of an
    /// enchanting table.
    ClickButton(i32),
    /// The player chooses the primary and secondary power of the beacon it has open and confirms,
    /// each named without `minecraft:`, such as `speed`. The instance refuses a power that the
    /// pyramid does not allow and a choice without a payment in the beacon.
    SetBeacon(String, Option<String>),
    /// The player presses a button (0 first) of the dialog that the instance showed. The player
    /// types these values in the inputs of those keys. The other inputs keep their values.
    ClickDialog(usize, Vec<(String, String)>),
    /// The player clicks the plugin click of the last message or book page that had one.
    ClickMessage,
    /// The player types these lines in the sign editor that was last opened, and closes it.
    TypeSign([String; 4]),
    /// The player turns to `(yaw, pitch)` where it stands.
    Look(f32, f32),
    /// The player starts to sprint (`true`) or stops (`false`). It sprints until it says
    /// otherwise, and swims when it sprints in water. It does not move by itself: see
    /// [`Action::MoveTo`].
    Sprint(bool),
    /// The player holds the sneak key (`true`) or lets go of it (`false`). It sneaks until it
    /// says otherwise. A sneaking player who uses an item on a block passes the block's own
    /// use by, as with a vanilla client.
    Sneak(bool),
    /// The player uses the item in its main hand towards `(yaw, pitch)`, such as casting
    /// a rod.
    UseItem(f32, f32),
    /// The player lets go of the item that it uses, such as a drawn bow, which then shoots. A
    /// bow shoots harder the longer it was drawn, up to 20 ticks.
    ReleaseItem,
    /// The player swings its arm at nothing: what an attack starts with.
    Swing,
    /// The player starts to dig a block.
    StartDig(i32, i32, i32),
    /// The player finishes the dig. In survival the instance refuses one that came sooner than
    /// the block takes to break, so leave steps between the two.
    FinishDig(i32, i32, i32),
    /// The player uses its hand on a face of a block: a right click.
    Use(i32, i32, i32, Face),
    /// The player uses its main hand on the nearest entity of this type that it sees: a right
    /// click. The type is named without `minecraft:`, such as `villager`. The run fails when the
    /// player sees none, so leave steps for the entity to appear. The instance ignores a use
    /// that is out of reach.
    UseEntity(String),
    /// The player leaves the instance. A player who is gone does nothing until it joins again.
    Leave,
    /// The player joins again, as the client of a player who left, or of one whom no
    /// [`Scenario::player`](crate::tools::harness::Scenario::player) names. A player who is
    /// still there leaves first. The join takes effect in this step, so the player acts again
    /// from the next one. What it sees from then on is recorded.
    Join,
    /// The player runs a command, typed without its `/`.
    Command(String),
}

/// A scripted step: an action of one player, or a look at the server list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Scripted {
    Act(String, Action),
    Console(String),
    Status,
    Restart,
}

/// What one simulated player is, apart from its name. The default is a
/// vanilla client of a player who is not an operator.
#[derive(Debug, Clone, Default)]
pub(crate) struct Persona {
    pub(crate) brand: Option<String>,
    pub(crate) channels: Vec<String>,
    pub(crate) operator: u8,
    /// Whether it notes where the entities stand.
    pub(crate) watches_entities: bool,
}

/// Where the instance of a run keeps its players.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayerStorage {
    /// Nowhere: the worlds are not saved.
    None,
    /// With the default world, which is saved.
    DefaultWorld,
}

/// The inputs of a run. A run is deterministic: the same scenario gives the
/// same observation log.
#[derive(Debug, Clone)]
pub struct Plan {
    pub(crate) seed: u64,
    pub(crate) packages: Vec<PathBuf>,
    pub(crate) under_test: bool,
    /// A package under test by path, instead of `OREWYN_PACKAGE`.
    pub(crate) tested: Option<PathBuf>,
    pub(crate) worlds: Vec<String>,
    pub(crate) generator: Option<String>,
    /// Whether the worlds have `vanilla:physics`.
    pub(crate) physics: bool,
    /// The chunks that players see to each side.
    pub(crate) view_distance: u8,
    /// The plugin that runs the mobs of every world, if any.
    pub(crate) mobs: Option<String>,
    /// Whether the worlds are the flat floor of [`Scenario::arena`](super::Scenario::arena).
    pub(crate) arena: bool,
    /// `(world, generator, seed)` of the worlds that differ from the rest.
    pub(crate) generated: Vec<(String, String, i64)>,
    /// `(world, dimension type)` of the worlds that are no overworld.
    pub(crate) dimensions: Vec<(String, String)>,
    pub(crate) players: Vec<String>,
    pub(crate) personas: BTreeMap<String, Persona>,
    pub(crate) player_storage: PlayerStorage,
    /// `(plugin ID, key, value)` of the `config.toml` of a plugin.
    pub(crate) settings: Vec<(String, String, String)>,
    /// Parts of vanilla survival that are off, such as `vanilla:redstone`.
    pub(crate) without: Vec<String>,
    /// `(path, contents)` of the data pack of the default world.
    pub(crate) data_pack: Vec<(String, Vec<u8>)>,
    pub(crate) steps: u64,
    /// Server ticks that one step lasts.
    pub(crate) step_ticks: u64,
    pub(crate) script: Vec<(u64, Scripted)>,
    pub(crate) reload_at: Option<u64>,
    pub(crate) name: String,
    /// How late a test of the harness itself makes it, at each thing that a busy machine
    /// could delay.
    #[cfg(test)]
    pub(crate) lag: std::time::Duration,
}

impl Plan {
    /// Whether the run restarts its instance, which then saves every world.
    pub(crate) fn restarts(&self) -> bool {
        self.script
            .iter()
            .any(|(_, what)| *what == Scripted::Restart)
    }

    pub(crate) fn new(name: &str) -> Self {
        Self {
            seed: 0,
            packages: Vec::new(),
            under_test: false,
            tested: None,
            worlds: Vec::new(),
            generator: None,
            physics: false,
            view_distance: 2,
            mobs: None,
            arena: false,
            generated: Vec::new(),
            dimensions: Vec::new(),
            players: Vec::new(),
            player_storage: PlayerStorage::None,
            personas: BTreeMap::new(),
            settings: Vec::new(),
            without: Vec::new(),
            data_pack: Vec::new(),
            steps: 10,
            step_ticks: STEP_TICKS,
            script: Vec::new(),
            reload_at: None,
            name: name.to_owned(),
            #[cfg(test)]
            lag: std::time::Duration::ZERO,
        }
    }
}

/// The world names of a plan as IDs (`arena-1` is `orewyn:arena-1`).
pub(crate) fn world_ids(worlds: &[String]) -> Vec<String> {
    if worlds.is_empty() {
        return vec!["orewyn:world".to_owned()];
    }
    worlds
        .iter()
        .map(|w| {
            if w.contains(':') {
                w.clone()
            } else {
                format!("orewyn:{w}")
            }
        })
        .collect()
}
