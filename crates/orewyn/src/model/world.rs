//! Worlds and what the kernel tells the edge about a player.

use crate::model::client::{Abilities, GameMode};
use crate::model::text::Text;

/// The ping IDs below this are the tick marks of a test harness.
const MARKS_END: i32 = i32::MIN / 2;

/// The ping ID that marks the end of tick `tick` for a test harness. It is far below the IDs
/// that a plugin is likely to choose, so the harness can tell the two apart.
#[must_use]
pub fn tick_mark(tick: u64) -> i32 {
    // Stops at the end of the range after 2^30 ticks, almost two years.
    let offset = i32::try_from(tick).unwrap_or(i32::MAX);
    i32::MIN.saturating_add(offset).min(MARKS_END - 1)
}

/// The tick that the ping `id` marks, if it is a tick mark.
#[must_use]
pub fn marked_tick(id: i32) -> Option<u64> {
    (id < MARKS_END)
        .then(|| u64::try_from(i64::from(id) - i64::from(i32::MIN)).ok())
        .flatten()
}

/// A world as the edge needs it: the dimension name and the spawn point.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldInfo {
    /// The world ID, `namespace:name`. It is the dimension name that the client sees.
    pub id: String,
    /// Where a player appears.
    pub spawn: (f64, f64, f64),
}

/// What changed in a chunk that the client has, to show it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChunkChange {
    /// The chunk as it is now, for a client that has not been sent it yet.
    pub chunk: std::sync::Arc<orewyn_shared::world::Chunk>,
    /// The new state of each changed block, in position order.
    pub blocks: Vec<([i32; 3], u32)>,
    /// The blocks whose block entity changed; `chunk` holds the new data.
    pub entities: Vec<[i32; 3]>,
    /// The light sections that changed, as bits: 0 is the section below the world.
    pub sky_light: u64,
    /// The same for block light.
    pub block_light: u64,
}

/// What the kernel asks the edge to do for one player.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerCommand {
    /// The whole world border, on each change.
    Border(Box<orewyn_shared::world::border::Border>),
    /// A sound, a level event or a block event.
    Effect(crate::model::WorldEffect),
    /// The world's age and time of day, in ticks.
    Time {
        /// Ticks that the world has run.
        game: u64,
        /// The time of day, counted over all days.
        day: u64,
        /// Ticks of day time for each tick, 0 when the clock is paused.
        rate: f32,
    },
    /// Sends a ping; the client answers with a pong of the same ID.
    Ping(i32),
    /// A custom payload for the client: a channel and at most 32767 bytes.
    Payload {
        /// `namespace:path`.
        channel: String,
        /// The bytes of the plugin that sends it.
        data: Vec<u8>,
    },
    /// Show another world: the respawn sequence
    /// ([ADR 0035](../../docs/adr/0035-respawn-sequence-for-a-world-change.md)).
    Respawn(WorldInfo),
    /// The kernel tick with this number is over. Sent only when a test harness asks
    /// ([ADR 0134](../../docs/adr/0134-the-harness-files-observations-by-tick.md)).
    TickEnd(u64),
    /// The tree of the commands that the player may run.
    CommandTree(Vec<crate::model::command::Node>),
    /// The operator level, 0 to 4, for the client's own shortcuts, such as F3+F4.
    OperatorLevel(u8),
    /// The completions that the client asked for.
    Suggestions {
        /// The ID of the request.
        id: i32,
        /// The completions.
        found: crate::model::command::Suggestions,
    },
    /// A system message (not chat).
    Message(Text),
    /// The tab list header and footer, as the join event resolved them.
    TabList {
        /// Above the player list.
        header: Text,
        /// Below the player list.
        footer: Text,
    },
    /// End the connection with this reason.
    Kick(Text),
    /// Move the player within its world: a setback. The edge drops the
    /// client's moves until the client confirms the teleport.
    Teleport {
        /// `[x, y, z]`, finite.
        position: [f64; 3],
        /// `[yaw, pitch]`, finite.
        rotation: [f32; 2],
    },
    /// A new game mode and the abilities that go with it.
    GameMode(GameMode, Abilities),
    /// New abilities in the same game mode.
    Abilities(Abilities),
    /// The chunk that the view is centred on. It comes before the chunks around it.
    ViewCenter {
        /// Chunk x.
        x: i32,
        /// Chunk z.
        z: i32,
    },
    /// Chunks to show, nearest first. The edge paces them by the client's rate.
    Chunks(Vec<std::sync::Arc<orewyn_shared::world::Chunk>>),
    /// Chunks that left the view, as `(x, z)`.
    Forget(Vec<(i32, i32)>),
    /// Blocks changed in a chunk that the client has.
    ChunkChanged(Box<ChunkChange>),
    /// The states of blocks, to undo what the client predicted.
    Blocks(Vec<([i32; 3], u32)>),
    /// The instance handled the client's block changes up to this sequence number.
    BlockAck(i32),
    /// Text above the hotbar.
    ActionBar(Text),
    /// A title and a subtitle in the middle of the screen.
    Title {
        /// The large line.
        title: Text,
        /// The line below it.
        subtitle: Text,
        /// Fade in, stay and fade out, in ticks.
        times: [i32; 3],
    },
    /// Takes the title off the screen.
    ClearTitle,
    /// Shows or changes a boss bar.
    BossBar {
        /// The bar's ID on the client; the host derives it from the plugin and its bar number.
        id: uuid::Uuid,
        /// The text above the bar.
        name: Text,
        /// How full, from 0 to 1.
        progress: f32,
        /// `pink`, `blue`, `red`, `green`, `yellow`, `purple` or `white`.
        color: String,
        /// 0 for a plain bar, or 6, 10, 12 or 20 notches.
        notches: u8,
    },
    /// Takes a boss bar away.
    RemoveBossBar(uuid::Uuid),
    /// Shows the sidebar, or changes it: a title and at most 15 lines, top first.
    Sidebar {
        /// The line above the others.
        title: Text,
        /// The lines, top first.
        lines: Vec<Text>,
    },
    /// Takes the sidebar away.
    ClearSidebar,
    /// Adds a team on the client, or changes it.
    Team {
        /// The team's name on the client; the host derives it from the plugin and its team name.
        name: String,
        /// Text before each member's name.
        prefix: Text,
        /// Text after each member's name.
        suffix: Text,
        /// A colour name such as `red` or `dark_blue`, or empty for none.
        color: String,
        /// The members' names.
        members: Vec<String>,
    },
    /// Removes a team from the client.
    RemoveTeam(String),
    /// Open a menu, or change the one that is open.
    OpenMenu(Box<crate::model::menu::Menu>),
    /// Close this menu, if it is open.
    CloseMenu(crate::model::menu::MenuId),
    /// Shows a plugin's dialog (`host:dialogs`).
    ShowDialog(Box<crate::model::Dialog>),
    /// Shows the dialog with this ID in the dialog registry (`/dialog show`).
    ShowRegistryDialog(i32),
    /// Closes the dialog: a plugin's own, or with `None` whatever is shown.
    CloseDialog(Option<crate::model::menu::MenuId>),
    /// Show the player's inventory or an open container as it is now.
    Window(Box<crate::model::item::Window>),
    /// Close the container screen with this ID, if it is open.
    CloseWindow(i32),
    /// Select this hotbar slot, 0 to 8.
    HeldSlot(u8),
    /// Show this experience bar.
    Experience(crate::model::experience::Experience),
    /// Changes what the client knows about the other players.
    Others(Vec<crate::model::tracking::Tracked>),
    /// Shows many particles with options.
    Particles(crate::model::particles::ParticleBatch),
    /// Shows particles.
    Particle {
        /// A vanilla particle with no options, without `minecraft:`.
        name: String,
        /// The centre.
        position: [f64; 3],
        /// The spread on each axis, in blocks.
        spread: [f32; 3],
        /// How many.
        count: u32,
    },
}

/// The worlds that an instance starts with.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldSet {
    /// The world players join.
    pub default: String,
    /// The most worlds, persistent and temporary.
    pub max: usize,
    /// The persistent worlds, in world-ID order.
    pub worlds: Vec<WorldInfo>,
}

impl Default for WorldSet {
    /// One world, `orewyn:world`, at the spawn point of 0.0.1.
    fn default() -> Self {
        Self {
            default: "orewyn:world".to_owned(),
            max: 64,
            worlds: vec![WorldInfo {
                id: "orewyn:world".to_owned(),
                spawn: (0.5, 64.0, 0.5),
            }],
        }
    }
}

impl WorldSet {
    /// The world with this ID.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&WorldInfo> {
        self.worlds.iter().find(|w| w.id == id)
    }

    /// The default world.
    #[must_use]
    pub fn default_world(&self) -> Option<&WorldInfo> {
        self.get(&self.default)
    }
}
