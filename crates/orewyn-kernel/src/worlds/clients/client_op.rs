//! The changes of a player's client that plugins ask for.

use super::SoundSource;
use crate::kernel::worlds::PermissionEntries;
use crate::model::{
    Abilities, BodyChange, Deed, DeedItem, GameMode, Handover, NamedSound, PlayerCommand, Station,
    Text, statistics::StatType,
};
use uuid::Uuid;

/// The most post effects on one screen, so that no plugin grows a player's file and packet
/// without end.
const MOST_POST_EFFECTS: usize = 1024;

/// A change of the post effects of one player, as vanilla's `/posteffect` makes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostEffectChange {
    /// Put this one last, if the player does not have it.
    Add(String),
    /// Take this one away.
    Remove(String),
    /// Take every one away.
    Clear,
    /// Have these, as written into the player's NBT.
    Replace(Vec<String>),
}

impl PostEffectChange {
    /// Changes `effects`; whether that changed them.
    pub(crate) fn apply(self, effects: &mut Vec<String>) -> bool {
        let before = effects.len();
        match self {
            Self::Add(id) if before < MOST_POST_EFFECTS && !effects.contains(&id) => {
                effects.push(id);
            }
            Self::Add(_) => {}
            Self::Remove(id) => effects.retain(|e| *e != id),
            Self::Clear => effects.clear(),
            Self::Replace(mut new) => {
                new.truncate(MOST_POST_EFFECTS);
                let changed = *effects != new;
                *effects = new;
                return changed;
            }
        }
        effects.len() != before
    }
}

/// A change of a player's client, as a plugin asked for it.
#[derive(Debug, Clone, PartialEq)]
pub enum ClientOp {
    /// End the connection with a reason.
    Kick(Text),
    /// End the connection with a reason that the client may translate.
    Disconnect(crate::model::Message),
    /// Move the player within its world.
    Teleport {
        /// `[x, y, z]`.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
    },
    /// Turn the player where it is.
    Turn(ViewAsk),
    /// A spectator's view through the entity with this UUID; `None` gives its own view back.
    Camera(Option<Uuid>),
    /// What `plugin` asks as the player's view distance; `None` takes its ask back.
    ViewDistance {
        /// The plugin that asks.
        plugin: String,
        /// The chunks that it asks for.
        chunks: Option<u32>,
    },
    /// What the plugin allows and denies to the player from now on.
    Permissions(PermissionEntries),
    /// A new game mode, with its vanilla abilities.
    GameMode(GameMode),
    /// New abilities.
    Abilities(Abilities),
    /// Something to show the client that changes no state of the kernel: an action bar, a title.
    Show(PlayerCommand),
    /// Play the totem animation with this item, for this client alone.
    Totem(String),
    /// Show the portal particles of a teleport around the player, to all who see them.
    TeleportParticles,
    /// Open a working station with no block.
    Station(Station),
    /// Open a written book with these pages.
    Book(Vec<Text>),
    /// Open the trade screen of a mob of the plugin, or change its offers.
    Trades(Box<crate::model::TradeMenu>),
    /// Open a sign editor with no sign in the world.
    SignEditor {
        /// The plugin that hears the answer.
        plugin: String,
        /// The plugin's number for the editor.
        number: u32,
        /// The four lines that the editor starts with.
        lines: Box<[Text; 4]>,
    },
    /// Play a sound that comes from another entity; the kernel names it when it applies.
    Sound(SoundSource, NamedSound),
    /// Change the post effects on the player's screen.
    PostEffects(PostEffectChange),
    /// Draw the player's waypoint differently.
    Waypoint(Box<crate::model::WaypointIcon>),
    /// Change the player's body.
    Body(BodyChange),
    /// Put the player to sleep, wake it or set its respawn point.
    Rest(crate::kernel::RestChange),
    /// Unlock or lock a recipe of the player's recipe book.
    Recipe {
        /// Its name, or `*` for every recipe.
        name: String,
        /// Unlock it; else lock it.
        give: bool,
    },
    /// Set a statistic, or add to it.
    Statistic {
        /// What it counts.
        kind: StatType,
        /// Its key, such as `minecraft:jump`.
        key: String,
        /// The new value, or what to add.
        value: i32,
        /// Whether `value` is added.
        add: bool,
    },
    /// Grant or revoke an advancement.
    Advancement {
        /// `namespace:path`.
        id: String,
        /// One criterion; every one when `None`.
        criterion: Option<String>,
        /// False to revoke.
        grant: bool,
    },
    /// Tell the player's advancements of something that a plugin did for them, such as an
    /// eye of ender that it threw.
    Deed(Box<Deed>),
    /// Tell the player's advancements of a trade with the entity of this UUID.
    VillagerTrade(Uuid, DeedItem),
    /// Tell the player's advancements that they sheared this gear off the mob of this UUID.
    Sheared(Uuid, DeedItem),
    /// Tell the player's advancements of an item that passed between them and the mob of
    /// this UUID, which is in their world.
    Handover(Handover, Uuid, DeedItem),
    /// Tell the player's advancements that an allay dropped this at the block there.
    AllayDrop([i32; 3], DeedItem),
    /// A plugin cured a zombie villager, which its advancements hear of.
    CuredZombieVillager {
        /// The zombie that it was.
        zombie: Uuid,
        /// The villager that it is now.
        villager: Uuid,
    },
    /// A catalyst bloomed where this mob died.
    Bloomed(Uuid),
    /// Start a bite on the player's line, with what the reel brings up; `None` ends it.
    Bite(Option<Box<crate::model::Baited>>),
}

/// How a plugin turns a player where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ViewAsk {
    /// Sets each angle of `[yaw, pitch]`, or adds to it where `relative` says so.
    Rotate {
        /// `[yaw, pitch]` in degrees, finite.
        rotation: [f32; 2],
        /// Whether the yaw and the pitch are added.
        relative: [bool; 2],
    },
    /// Looks from the eyes or the feet of the player.
    Face {
        /// Whether from the eyes.
        from_eyes: bool,
        /// At what.
        target: Facing,
    },
}

/// What a player is made to look at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Facing {
    /// A point, finite.
    Point([f64; 3]),
    /// The player or entity with a UUID, in the player's world.
    Entity {
        /// Who.
        uuid: Uuid,
        /// Whether at its eyes, not at its feet.
        eyes: bool,
    },
}
