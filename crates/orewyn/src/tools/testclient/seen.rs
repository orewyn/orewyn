//! What a client is shown.

use crate::protocol::generated::types::SoundSource;
use crate::tools::testclient::packs::PackShown;

/// Something the instance showed the client.
#[derive(Debug, Clone, PartialEq)]
pub enum Seen {
    /// `start_configuration`: follow it with [`crate::tools::testclient::TestClient::reconfigure`].
    Reconfigure,
    /// The sign editor opened: the sign, and whether on its front.
    SignEditor([i32; 3], bool),
    /// A written book opened: its pages, as markup.
    WrittenBook(Vec<String>),
    /// A world change: `respawn`, the spawn position, and level chunks load start.
    Respawn {
        /// The dimension name.
        dimension: String,
        /// Where the client was put.
        position: (f64, f64, f64),
        /// Whether `level_chunks_load_start` followed.
        chunks_load_start: bool,
    },
    /// The statistics screen's numbers: the ID of the type, of the key and the value.
    Statistics(Vec<(i32, i32, i32)>),
    /// A change of the advancement screen.
    Advancements {
        /// The advancements that show a toast when done, of those that became visible.
        toasts: Vec<String>,
        /// The advancements and criteria that have been obtained.
        obtained: Vec<(String, String)>,
    },
    /// A system message, as [`crate::tools::testclient::markup`] writes it.
    Message(String),
    /// The operator warning of a full disk or a failing save.
    LowDiskSpace,
    /// A custom payload: its channel and its bytes.
    Payload(String, Vec<u8>),
    /// A cookie to keep: name and bytes.
    Cookie(String, Vec<u8>),
    /// The links of the pause menu, as label (a translated one is its kind) and URL.
    ServerLinks(Vec<(String, String)>),
    /// A resource pack offered or removed in play.
    Pack(PackShown),
    /// Go to the instance at this host and port.
    Transfer(String, i32),
    /// The action bar, as markup.
    ActionBar(String),
    /// A title: the title and the subtitle, as markup, and the times in ticks.
    Title {
        /// The large line.
        title: String,
        /// The line below it.
        subtitle: String,
        /// Fade in, stay and fade out.
        times: (i32, i32, i32),
    },
    /// The title was taken off; whether the times were reset too.
    TitlesCleared(bool),
    /// The instance disconnected the client.
    Disconnected(String),
    /// A setback teleport. Confirm it with [`TestClient::confirm_teleport`].
    Teleport {
        /// The teleport ID.
        id: i32,
        /// The target.
        position: (f64, f64, f64),
        /// `(yaw, pitch)`.
        rotation: (f32, f32),
    },
    /// A boss bar appeared: its name as markup, how full, and its colour.
    BossBar {
        /// The name.
        name: String,
        /// From 0 to 1.
        progress: f32,
        /// The colour, such as `Red`.
        color: String,
    },
    /// A boss bar's name changed.
    BossBarName(String),
    /// A boss bar's progress changed.
    BossBarProgress(f32),
    /// A boss bar went away.
    BossBarRemoved,
    /// A waypoint of the locator bar started, moved or went away.
    Waypoint(Box<crate::protocol::generated::play::clientbound::Waypoint>),
    /// What is new of a filled map.
    MapData(Box<crate::protocol::generated::play::clientbound::MapItemData>),
    /// The sidebar's title, as markup: when it appears or changes.
    Sidebar(String),
    /// A sidebar line, as markup, with its score: the highest is at the top.
    SidebarLine(String, i32),
    /// A sidebar line went away.
    SidebarLineRemoved,
    /// The sidebar went away.
    SidebarRemoved,
    /// A sidebar line with a text in place of its score: the line, the score and the text.
    SidebarScoredLine(String, i32, String),
    /// The numbers under names appeared or changed: the title that follows them.
    BelowName(String),
    /// The numbers under names went away.
    BelowNameRemoved,
    /// The numbers of the tab list appeared or changed.
    ListScores,
    /// The numbers of the tab list went away.
    ListScoresRemoved,
    /// A number beside a name: the place (`below-name` or `list`), the name and the number.
    Score(&'static str, String, i32),
    /// A name lost its number in a place.
    ScoreRemoved(&'static str, String),
    /// An objective of the scoreboard of the instance, with its title.
    Objective(String, String),
    /// An objective of the scoreboard of the instance is gone.
    ObjectiveRemoved(String),
    /// The objective that a slot shows, empty for none.
    Display(i32, String),
    /// A score of the scoreboard of the instance: objective, holder and number.
    ObjectiveScore(String, String, i32),
    /// A score of the scoreboard of the instance is gone: objective and holder.
    ObjectiveScoreRemoved(String, String),
    /// A team was added or changed: its prefix and suffix as markup, and its colour, such as `Red`.
    Team {
        /// The team's name on the client.
        name: String,
        /// Before each member's name.
        prefix: String,
        /// After each member's name.
        suffix: String,
        /// The colour, if any.
        color: Option<String>,
        /// The members, when the team is added; empty when it changes.
        members: Vec<String>,
        /// Who sees the name tags, whom members push and whether they see each other
        /// when invisible; `None` when the team sets no rule.
        rules: Option<(String, String, bool)>,
    },
    /// Players joined a team: the team, then their names.
    TeamJoined(String, Vec<String>),
    /// Players left a team.
    TeamLeft(String, Vec<String>),
    /// A team was removed.
    TeamRemoved(String),
    /// Particles: the particle, such as `Flame`, the centre, the spread and the count.
    Particles(String, (f64, f64, f64), (f32, f32, f32), i32),
    /// A level event: its number, the block, the data and whether it is heard everywhere.
    LevelEvent(i32, (i32, i32, i32), i32, bool),
    /// A sound: its ID in the sound registry, the place, the volume, the pitch and the
    /// category.
    Sound(i32, (f64, f64, f64), f32, f32, SoundSource),
    /// A sound sent by name, at a place.
    PlayedSound {
        /// `namespace:path`.
        name: String,
        /// The volume slider, such as `Player`.
        category: String,
        /// The place.
        at: (f64, f64, f64),
        /// The volume.
        volume: f32,
        /// The pitch.
        pitch: f32,
        /// The seed.
        seed: i64,
    },
    /// A sound that follows an entity, sent by name.
    EntitySound {
        /// `namespace:path`.
        name: String,
        /// The volume slider.
        category: String,
        /// The entity's ID on this client.
        entity: i32,
        /// The volume.
        volume: f32,
        /// The pitch.
        pitch: f32,
        /// The seed.
        seed: i64,
    },
    /// The instance stopped sounds: of this name, of this category, both or all.
    SoundStopped {
        /// The sound, or every one.
        name: Option<String>,
        /// The volume slider, or every one.
        category: Option<String>,
    },
    /// A block event: the block, its two bytes and the ID in the block registry.
    BlockEvent((i32, i32, i32), u8, u8, i32),
    /// A ping with this number, from a plugin or, after each tick, from a test harness that
    /// asks (`crate::model::tick_mark`). The client does not answer it; call [`TestClient::pong`].
    Ping(i32),
    /// A test instance block's words on the typed test, as markup, and its structure's size.
    TestStatus(String, Option<[i32; 3]>),
    /// The instance answered a dig or a use with this sequence number.
    BlockAck(i32),
    /// The client views through the entity with this ID; its own ID gives its view back.
    Camera(i32),
    /// A weather game event: rain starts (1) or ends (2), or its (7) or thunder's (8) level.
    Weather(u8, f32),
    /// The game mode changed to this vanilla ID (0 survival to 3 spectator).
    GameMode(u8),
    /// Whether only unlocked recipes can be crafted.
    LimitedCrafting(bool),
    /// A menu on another screen than a chest: its menu registry ID and title.
    MenuScreenOpened(i32, String),
    /// A menu screen opened: its rows of 9 slots and its title as markup.
    MenuOpened(i32, String),
    /// The items of the open menu, when they are sent.
    MenuItems(Vec<crate::tools::testclient::menu::ShownItem>),
    /// The instance closed the menu.
    MenuClosed,
    /// A dialog that the instance defines in the packet.
    Dialog(crate::tools::testclient::dialog::ShownDialog),
    /// A dialog of the dialog registry, by its ID.
    RegistryDialog(i32),
    /// The instance closed the dialog.
    DialogCleared,
    /// A container screen opened: its window and its ID in the menu registry.
    ScreenOpened {
        /// The window.
        window: i32,
        /// The ID in the menu registry.
        menu: i32,
    },
    /// The contents of the inventory or of a container.
    Screen(crate::tools::testclient::inventory::Screen),
    /// A number of a screen, such as the progress of a furnace.
    ScreenData(i16, i16),
    /// The instance selected a hotbar slot.
    HeldSlot(i32),
    /// An item on the ground, or a pickup.
    Dropped(crate::tools::testclient::inventory::Dropped),
    /// A change of the recipe book.
    Book(crate::tools::testclient::book::BookSeen),
    /// Attributes of the player itself: each registry ID and the amounts that modify it.
    Attributes(Vec<(i32, Vec<f64>)>),
    /// The experience bar.
    Experience {
        /// The part of the next level, 0 to 1.
        progress: f32,
        /// The level.
        level: i32,
        /// All points ever collected.
        total: i32,
    },
    /// Completions: where they start, how much they replace, and the words.
    Suggestions(i32, i32, Vec<String>),
    /// The abilities packet.
    Abilities {
        /// May start flying.
        may_fly: bool,
        /// Flies now.
        flying: bool,
        /// Breaks blocks at once.
        instabuild: bool,
        /// The flying speed.
        fly_speed: f32,
    },
}
