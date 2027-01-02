//! What the kernel tells the edge about a player.
use crate::model::{Abilities, ChunkChange, GameMode, TestDescription, Text, WorldInfo, command};
/// What the kernel asks the edge to do for one player.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PlayerCommand {
    /// A line of chat ([ADR-2622](../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).
    Chat(Box<crate::model::ChatLine>),
    /// Takes the signed message with this signature off the chat.
    DeleteChat(Vec<u8>),
    /// The chunks around the player that the client shows from now on.
    ViewDistance(u32),
    /// The chunks around the player that the client simulates from now on.
    SimulationDistance(u32),
    /// The disk is nearly full or a save failed: an operator is warned.
    LowDiskSpace,
    /// The whole world border, on each change.
    Border(Box<orewyn_shared::world::border::Border>),
    /// The tags of every registry, after a reload of the data packs.
    Tags(Box<crate::model::Tags>),
    /// The statistics that changed since the client last asked.
    Statistics(Vec<crate::model::statistics::Stat>),
    /// A sound, a level event or a block event.
    Effect(crate::model::WorldEffect),
    /// The world's time, and how fast it and the game run.
    Time(crate::model::time::TimeShown),
    /// A change of rain or thunder.
    Weather(crate::model::WeatherShown),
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
    /// Show another world ([ADR-0032](../../docs/adr/ADR-0032-respawn-sequence-for-a-world-change.md)).
    Respawn(WorldInfo),
    /// Bring a dead player back ([ADR-0270](../../docs/adr/ADR-0270-death-and-respawn.md)).
    Revive {
        /// Where.
        world: WorldInfo,
        /// Another world than the one it died in: the client starts over.
        new_level: bool,
    },
    /// This kernel tick is over, for a test harness that asks ([ADR-0105](../../docs/adr/ADR-0105-the-harness-files-observations-by-tick.md)).
    TickEnd(u64),
    /// The tree of the commands that the player may run.
    CommandTree(Vec<command::Node>),
    /// [`Self::CommandTree`] for a proxy, with what plugins say of its commands, by name.
    ProxyTree(Vec<command::Node>, command::ProxySaid),
    /// The operator level, 0 to 4, for the client's own shortcuts, such as F3+F4.
    OperatorLevel(u8),
    /// Whether the debug screen hides coordinates and the like (`reduced_debug_info`).
    ReducedDebugInfo(bool),
    /// Whether only unlocked recipes can be crafted (`limited_crafting`).
    LimitedCrafting(bool),
    /// The completions that the client asked for.
    Suggestions {
        /// The ID of the request.
        id: i32,
        /// The completions.
        found: command::Suggestions,
    },
    /// The screen of a block.
    BlockScreen(crate::model::BlockScreen),
    /// A test instance block's screen: the typed test, `None` if unknown, and its size.
    TestStatus(Option<TestDescription>, Option<[i32; 3]>),
    /// A system message (not chat).
    Message(Text),
    /// The tab list header and footer: from the join event or from a plugin.
    TabList {
        /// Above the player list.
        header: Text,
        /// Below the player list.
        footer: Text,
    },
    /// Plugin links of the pause menu as label and URL; `None`: the config's.
    ServerLinks(Option<Vec<(String, String)>>),
    /// A plugin's resource pack to offer or take away.
    ResourcePack(super::PackCommand),
    /// What a fight does to the player's own entity.
    Combat(super::CombatCommand),
    /// The difficulty of the world that the player is in.
    Difficulty(super::Difficulty),
    /// End the connection with this reason.
    Kick(Text),
    /// End the connection with a reason that the client may translate.
    Disconnect(crate::model::Message),
    /// A setback within the world; the edge drops moves until the client confirms it.
    Teleport {
        /// `[x, y, z]`, finite.
        position: [f64; 3],
        /// `[yaw, pitch]`, finite.
        rotation: [f32; 2],
    },
    /// Turn the player to `[yaw, pitch]`, finite, where it is.
    Turn([f32; 2]),
    /// The client's vehicle is put where the instance has it, after a move that it refused.
    MoveVehicle(crate::model::Steering),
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
    ChunkChanged(std::sync::Arc<ChunkChange>),
    /// Fake blocks of this player that change.
    FakeBlocks(Box<crate::model::FakeBlocks>),
    /// The crack of digging on a block (a stage above 9 is none), under its own negative ID.
    Crack {
        /// Which crack.
        id: i32,
        /// The block.
        pos: [i32; 3],
        /// 0 to 9.
        stage: u8,
    },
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
    /// One part of `/title`.
    TitlePart(crate::model::TitlePart),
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
    /// What this player sees in place of the world's time, weather or border.
    Environment(crate::model::EnvironmentChange),
    /// Every post effect that is on the player's screen from now on.
    PostEffects(Vec<String>),
    /// Takes a boss bar away.
    RemoveBossBar(uuid::Uuid),
    /// Changes the sidebar, a team or the numbers beside names.
    Board(Box<crate::model::board::BoardCommand>),
    /// Outlines the entity with this kernel ID, or ends it.
    Outline(u64, Option<crate::model::Outline>),
    /// Shows the player with this kernel ID as something else from the next time that it
    /// comes into view, or as itself again.
    Disguise(u64, Option<std::sync::Arc<crate::model::Disguise>>),
    /// What is new of a filled map.
    Map(Box<crate::model::map::MapUpdate>),
    /// Open a menu, or change the one that is open.
    OpenMenu(Box<crate::model::menu::Menu>),
    /// Close this menu, if it is open.
    CloseMenu(crate::model::menu::MenuId),
    /// Shows a plugin's dialog (`host:dialogs`).
    ShowDialog(Box<crate::model::Dialog>),
    /// Shows the dialog with this ID in the dialog registry (`/dialog show`).
    ShowRegistryDialog(i32),
    /// The first of these dialogs (encoded NBT) is shown; [`DIALOG_LINK`](super::DIALOG_LINK).
    ShowInlineDialog(Vec<(String, Vec<u8>)>),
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
    /// The items of this group, an item's name, cannot be used for so many ticks.
    Cooldown(String, u32),
    /// Stops sounds: those of a name, of a category, both or all.
    StopSound {
        /// The sound, or every one.
        name: Option<String>,
        /// The category, or every one.
        category: Option<crate::model::SoundCategory>,
    },
    /// Shows many particles with options.
    Particles(crate::model::particles::ParticleBatch),
    /// Shows one packet of particles of one kind.
    Particle {
        /// The particle, its options and whether it is forced.
        style: crate::model::particles::ParticleStyle,
        /// The centre.
        position: [f64; 3],
        /// The spread on each axis, in blocks.
        spread: [f32; 3],
        /// The most that each flies off with; 0 leaves them where they are.
        speed: f32,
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
    /// Whether a plugin unlisted this player from everyone: ping and Query leave them out.
    Vanished(bool),
    /// The nickname of the player, which the server list and Query name them by.
    Nickname(Option<String>),
    /// Opens a book that a plugin wrote.
    OpenBook(Box<crate::model::BookView>),
    /// Opens the written book that the player holds in this hand.
    ReadBook(crate::model::Hand),
    /// As `Respawn`, with no loading screen where the client's level fits.
    MoveSeamlessly(WorldInfo),
    /// Turn the player by parts or towards something.
    TurnView(crate::model::ViewTurn),
}
