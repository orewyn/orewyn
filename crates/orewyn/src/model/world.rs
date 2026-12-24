//! Worlds and what the kernel tells the edge about a player.

use crate::model::client::{Abilities, GameMode};
use crate::model::text::Text;

/// A world as the edge needs it: the dimension name and the spawn point.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorldInfo {
    /// The world ID, `namespace:name`. It is the dimension name that the client sees.
    pub id: String,
    /// Where a player appears.
    pub spawn: (f64, f64, f64),
}

/// What changed in a chunk that the client has, to show it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChunkChange {
    /// The chunk as it is now, for a client that has not been sent it yet.
    #[serde(with = "crate::model::chunk_bytes::one")]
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
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PlayerCommand {
    /// The chunks around the player that the client shows from now on.
    ViewDistance(u32),
    /// The chunks around the player that the client simulates from now on.
    SimulationDistance(u32),
    /// The disk is nearly full or a save failed: an operator is warned.
    LowDiskSpace,
    /// The whole world border, on each change.
    Border(Box<orewyn_shared::world::border::Border>),
    /// The statistics that changed since the client last asked.
    Statistics(Vec<crate::model::statistics::Stat>),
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
    /// Stores a cookie on the client, or sends it to another instance.
    Travel(crate::model::Travel),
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
    /// Bring a dead player back at a spawn point
    /// ([ADR i0200](../../docs/adr/i0200-death-and-respawn.md)).
    Revive {
        /// Where.
        world: WorldInfo,
        /// Another world than the one it died in: the client starts over.
        new_level: bool,
    },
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
    /// The tab list header and footer: from the join event or from a plugin.
    TabList {
        /// Above the player list.
        header: Text,
        /// Below the player list.
        footer: Text,
    },
    /// The links of the pause menu, as label and URL, that plugins set for
    /// this player; `None` shows those of the config again.
    ServerLinks(Option<Vec<(String, String)>>),
    /// What a fight does to the player's own entity.
    Combat(super::CombatCommand),
    /// The difficulty of the world that the player is in.
    Difficulty(super::Difficulty),
    /// End the connection with this reason.
    Kick(Text),
    /// End the connection with a reason that the client may translate.
    Disconnect(crate::model::Message),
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
    Chunks(
        #[serde(with = "crate::model::chunk_bytes::many")]
        Vec<std::sync::Arc<orewyn_shared::world::Chunk>>,
    ),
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
    /// Change what the client's recipe book holds, or show a ghost recipe.
    RecipeBook(Box<crate::model::item::BookUpdate>),
    /// Close the container screen with this ID, if it is open.
    CloseWindow(i32),
    /// Select this hotbar slot, 0 to 8.
    HeldSlot(u8),
    /// Change the advancement screen or tell of an advancement.
    Advancements(Box<crate::model::AdvancementCommand>),
    /// Show this experience bar.
    Experience(crate::model::experience::Experience),
    /// Changes what the client knows about the other players.
    Others(Vec<crate::model::tracking::Tracked>),
    /// Plays a sound that a plugin asked for.
    Sound(crate::model::SoundFrom, crate::model::NamedSound),
    /// Stops sounds: those of a name, of a category, both or all.
    StopSound {
        /// The sound, or every one.
        name: Option<String>,
        /// The category, or every one.
        category: Option<crate::model::SoundCategory>,
    },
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
    /// A message of the instance's operator that the client may translate.
    SystemMessage {
        /// What the player reads.
        message: crate::model::Message,
        /// Above the hotbar rather than in the chat.
        overlay: bool,
    },
    /// Whether a plugin unlisted this player from everyone, so that the server list
    /// ping and Query leave them out. It is for the edge: the client gets nothing.
    Vanished(bool),
}
