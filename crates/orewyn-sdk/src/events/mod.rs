//! Events: what the host raises, and the decisions a plugin returns.
//!
//! A handler gets one typed event and returns [`Decisions`] for it. The
//! builder of each event has one method for each decision kind that each
//! field's merge rule permits, and no other. A Cancel on a field that has no
//! Veto rule does not compile:
//!
//! ```
//! use orewyn::prelude::*;
//!
//! let d: Decisions<StatusPing> = Decisions::new()
//!     .set_motd(text!("Welcome"))
//!     .set_max(100);
//! assert_eq!(d.len(), 2);
//! ```
//!
//! ```compile_fail
//! use orewyn::prelude::*;
//! // The MOTD has no Veto rule, so there is no `cancel` on a ping.
//! let _ = Decisions::<StatusPing>::new().cancel();
//! ```

mod act;
mod act_wit;
mod advancement;
mod answers;
mod block;
mod build;
mod change;
mod chat;
mod click;
mod client;
mod command;
mod connection;
mod containers;
pub(crate) mod convert;
mod custom;
mod custom_click;
mod damage;
mod decisions;
mod decl;
mod dialog;
mod drops;
mod entity_acts;
mod flow;
mod gateway;
mod hit;
mod interact;
mod interaction;
mod item;
mod life;
mod lightning;
mod login;
mod loot;
mod menu;
mod message_click;
mod mob;
pub(crate) mod outward;
mod player;
mod portal;
mod progress;
mod raised;
mod recipe;
mod resource_pack;
mod rest;
mod ride;
mod screen;
mod set_command;
mod status;
mod typed_text;
mod use_item;
mod world_events;

#[cfg(test)]
mod tests;

use alloc::vec::Vec;
use core::marker::PhantomData;

pub use act::{
    ACT_FIELDS, BOOK_FIELDS, ENCHANT_FIELDS, EXPERIENCE_FIELDS, ExperienceCause,
    PlayerCreativeText, PlayerEditBook, PlayerEditSign, PlayerEnchantItem, PlayerExperience,
    PlayerRenameItem, PlayerStepOnBlock, PlayerTakeLecternBook, RENAME_FIELDS, SIGN_FIELDS,
};
pub use advancement::{AdvancementLoad, AdvancementReward};
pub use block::{
    BlockBurn, BlockDecay, BlockExplode, BlockFade, BlockFlow, BlockForm, BlockGrow, BlockIgnite,
    BlockPiston, BlockSpread,
};
pub use build::{
    BREAK_FIELDS, BlockDrop, BlockUpdate, PLACE_FIELDS, PlayerBreakBlock, PlayerPlaceBlock,
};
pub use change::{
    GameModeCause, PlayerGameMode, PlayerJump, PlayerPush, PlayerSettings, PlayerSwapHands,
    PlayerTeleport, PlayerToggleFlight, PlayerToggleGlide, PlayerToggleSneak, PlayerToggleSprint,
    TeleportCause,
};
pub use chat::{CHAT_FIELDS, PlayerChat};
pub use command::{
    COMMAND_FIELDS, CommandCall, CommandHeard, CommandSource, PlayerCommand, PlayerCommandSuggest,
};
pub use containers::{
    PlayerContainerClose, PlayerContainerCraft, PlayerContainerDrag, PlayerContainerOpen,
};
pub use convert::{RawReaction, Reaction};
pub use typed_text::{TextKind, TypedText, Verdict, moderate};
mod effect;
mod exertion;
mod fact_payloads;
mod facts;
pub use answers::{AnswerScreen, PlayerAnswerRefused, PlayerSignAnswer};
pub use connection::PlayerConnection;
pub use custom_click::PlayerCustomClick;
pub use damage::{DAMAGE_FIELDS, PlayerDamage};
pub use decisions::{Cancellable, FieldDef, Hit, Kind, Modifier, Op, Rule, Step, Value};
pub use dialog::{DialogValue, PlayerDialogAnswer};
pub use drops::{Droppable, Experienced, Savable};
pub use effect::{EFFECT_FIELDS, EffectAction, PlayerEffectChange};
pub use entity_acts::{
    BreakCause, BreakEntity, BreakLoss, FishState, Impact, PlayerBreakHanging, PlayerEditStand,
    PlayerFish, PlayerLeashEntity, PlayerPlaceHanging, PlayerShearEntity, PlayerShoot,
    PlayerUnleashEntity, ProjectileHit, StandAction,
};
pub use exertion::PlayerExertion;
pub use facts::{
    Fact, Killer, PlayerBroke, PlayerCrafted, PlayerDied, PlayerDropped, PlayerFell, PlayerHit,
    PlayerHurt, PlayerInteracted, PlayerMined, PlayerPickedUp, PlayerQuit, PlayerUsed,
    PlayerUsedRecipe,
};
pub use flow::{ItemCause, ItemFlow, ItemOwner};
pub use gateway::{GatewayEntry, GatewayTraveller};
#[cfg(orewyn_blocks)]
pub(crate) use hit::hit_target;
pub use hit::{HitTarget, PlayerAttack, PlayerInteractEntity, TargetEntity};
pub use interact::{InteractAction, PlayerInteract};
pub use interaction::{
    BlockFace, ClickMode, DigStage, Hand, PlayerContainerClick, PlayerDig, PlayerHeldSlot,
    PlayerPayload, PlayerSwing, PlayerUseItem, PlayerUseOnBlock,
};
pub use item::{
    ITEM_FIELDS, PlayerConsumeItem, PlayerDamageItem, PlayerDropItem, PlayerPickupItem,
};
pub use life::{DEATH_FIELDS, PlayerDeath, PlayerRespawn, RESPAWN_FIELDS};
pub use lightning::{LightningCause, LightningStrike};
pub use loot::{LootLoad, LootMap};
pub use menu::{PlayerMenuClick, PlayerMenuClosed, PlayerMenuText, PlayerMenuTrade};
pub use message_click::PlayerMessageClick;
pub use mob::{EntityDamage, EntityDeath};
pub use player::{JOIN_FIELDS, LOGIN_FIELDS};
pub use player::{PlayerJoin, PlayerLogin, PlayerMove, PlayerPong, PlayerSwitch};
pub use portal::{PORTAL_FIELDS, PlayerPortal, PortalKind};
pub use progress::{AdvancementDone, AdvancementRevoke, StatisticChange};
pub use raised::Raised;
pub use recipe::RecipeLoad;
pub use resource_pack::{PackState, PlayerResourcePack};
pub use rest::{PlayerRespawnPoint, PlayerSleep, PlayerWake, REST_FIELDS, WakeReason};
pub use ride::{DismountReason, PlayerDismount, PlayerMount, PlayerVehicleMove};
pub use set_command::{CommandBlockMode, CommandHolder, PlayerSetCommand};
pub use status::{PING_FIELDS, SampleEntry, StatusPing, StatusView};
pub use use_item::{ITEM_ON_BLOCK_FIELDS, PlayerIgnite, PlayerUseBucket, PlayerUseItemOnBlock};
pub use world_events::{EventEntity, WorldEvent, WorldEventKind, WorldSetting};

/// A decision on one field of one event.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// The field, such as `motd`.
    pub field: &'static str,
    /// What to do with it.
    pub op: Op,
}

/// An event type that a plugin can decide on.
pub trait Event: Sized {
    /// The event ID, such as `orewyn:status/ping`.
    const NAME: &'static str;

    /// The event, when `raised` is one of this type.
    fn from_raised(raised: &Raised) -> Option<&Self>;
}

/// The decisions of one handler for one event of type `E`.
///
/// Only the methods that the fields of `E` allow exist. See the [module](self).
#[derive(Debug, Clone, PartialEq)]
pub struct Decisions<E> {
    list: Vec<Decision>,
    event: PhantomData<fn() -> E>,
}

impl<E> Default for Decisions<E> {
    fn default() -> Self {
        Self::new()
    }
}

impl<E> Decisions<E> {
    /// No decisions: the plugin has no opinion.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            list: Vec::new(),
            event: PhantomData,
        }
    }

    /// The number of decisions.
    #[must_use]
    pub fn len(&self) -> usize {
        self.list.len()
    }

    /// Whether there are no decisions.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The decisions, in the order they were added.
    #[must_use]
    pub fn as_slice(&self) -> &[Decision] {
        &self.list
    }

    pub(crate) fn push(mut self, field: &'static str, op: Op) -> Self {
        self.list.push(Decision { field, op });
        self
    }

    /// The list, for the dispatcher.
    #[must_use]
    pub fn into_list(self) -> Vec<Decision> {
        self.list
    }
}

/// Whether two event IDs are the same. A `const fn`, so that a handler whose
/// event type is not the event that its attribute names fails to compile.
#[must_use]
pub const fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}
