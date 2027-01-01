//! The events at the plugin boundary, in neutral types; the host maps them to `orewyn:plugin`.

mod block_change;
mod decision;

pub use block_change::BlockChange;
pub use decision::{Datum, Decision, Modifier, Op, Step};

use crate::model::{ClientAction, ConnectionInfo, PlayerProfile, StatusRequest};
use orewyn_contracts::contracts::Handle;

pub use super::act_call::{ActCall, ClickFacts, ExperienceCause, PlayerAct};
pub use super::apply_call::{ApplyRequest, Verdict};
pub(crate) use super::build_call::drop_element;
pub use super::build_call::{BuildAct, BuildCall};
pub use super::change_call::{Change, ChangeCall, ModeCause, Teleport, TeleportCause};
pub use super::command_call::{
    CommandCall, CommandEntity, CommandProfile, CommandSource, CommandValue, ConsoleCommand, Heard,
};
pub use super::damage_call::{DamageCall, EventEntity, MobDeathCall};
pub use super::effect_call::EffectCall;
pub(crate) use super::entity_act_call::{
    BREAK_ENTITY, BREAK_HANGING, EDIT_STAND, FISH, LEASH, PLACE_HANGING, PROJECTILE_HIT, SHEAR,
    SHOOT, UNLEASH,
};
pub use super::entity_act_call::{
    BreakCause, BreakLoss, EntityAct, EntityActCall, FishState, Impact, StandAction,
};
pub use super::gateway_call::{GatewayCall, GatewayTraveller};
pub use super::item_call::{ItemActKind, ItemCall};
pub use super::life_call::{Doomed, LifeCall};
pub use super::lightning_call::{LightningCall, LightningCause};
pub use super::portal_call::{PortalKind, PortalTravel};
pub use super::rest_call::{RestAct, RestCall, WakeReason};
pub use super::target_call::{HitTarget, TargetEntity};

/// What a login event carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginInfo {
    /// Who.
    pub profile: PlayerProfile,
    /// How they connected.
    pub connection: ConnectionInfo,
    /// Players online or logging in, before this one.
    pub online: u32,
    /// The player limit.
    pub max: u32,
    /// The cookies of the client that plugins asked for.
    pub cookies: Vec<(String, Vec<u8>)>,
}

/// What a join event carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinInfo {
    /// The player.
    pub player: Handle,
    /// Who.
    pub profile: PlayerProfile,
}

/// What a client event carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientEvent {
    /// The player.
    pub player: Handle,
    /// Orders the actions of a client across event types.
    pub seq: u64,
    /// The arrival of the action behind it, if a client's action raised it.
    pub arrival: Option<u32>,
    /// What it did.
    pub action: ClientAction,
    /// The declaration that the line of an `orewyn:player/command` matched, unless built in.
    pub command: Option<Box<CommandCall>>,
    /// For `orewyn:player/attack` and `interact-entity`: what is hit or used.
    pub target: Option<HitTarget>,
    /// For `swing`, `dig`, `use-on-block` and `use-item`: what was clicked.
    pub click: Option<ClickFacts>,
}

/// What an event is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// A server list request.
    Ping(StatusRequest),
    /// A login.
    Login(LoginInfo),
    /// A player entering play.
    Join(JoinInfo),
    /// A proxy about to move a player.
    Switch(crate::model::SwitchRequest),
    /// Something a client did.
    Client(ClientEvent),
    /// A command of the console or RCON.
    Console(ConsoleCommand),
    /// A block that is about to change by itself.
    Block(BlockChange),
    /// A player about to travel through a portal.
    Portal(PortalTravel),
    /// Something in a gateway that has no exit.
    Gateway(GatewayCall),
    /// A lightning bolt about to come down.
    Lightning(LightningCall),
    /// What a player changed, or is about to.
    Change(ChangeCall),
    /// A player about to lie down, get up or keep a respawn point.
    Rest(RestCall),
    /// A player's item is about to be dropped, picked up, consumed or damaged.
    Item(ItemCall),
    /// A player about to break or place a block.
    Build(BuildCall),
    /// What a player is about to do that waits for plugins.
    Act(ActCall),
    /// What a player or a projectile is about to do to an entity or with one.
    EntityAct(EntityActCall),
    /// A player about to be hurt.
    Damage(DamageCall),
    /// A mob with no health.
    MobDeath(MobDeathCall),
    /// A player about to get or lose a status effect.
    Effect(EffectCall),
    /// A player about to die or respawn.
    Life(LifeCall),
    /// The payload of an event that a plugin defines.
    Custom(Vec<u8>),
    /// A world event; it has no field and reaches react handlers only.
    World(crate::kernel::plugin::WorldEvent),
}

impl Body {
    /// The item and the block that a subscription can choose the event by.
    pub(crate) fn item_use(&self) -> Option<(&str, &str)> {
        match self {
            Self::Build(BuildCall {
                act: BuildAct::ItemOnBlock { item, block_id, .. },
                ..
            }) => Some((item, block_id)),
            _ => None,
        }
    }
}

/// One event in a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The event ID.
    pub id: u64,
    /// The world; empty if the event has none.
    pub world: String,
    /// The input.
    pub body: Body,
}

/// All events of one type in a tick, for one plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Batch {
    /// The event type.
    pub event: String,
    /// The events, in raise order.
    pub items: Vec<Item>,
}

/// What a plugin decided for a batch: one list for each item, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct BatchDecisions {
    /// The event type.
    pub event: String,
    /// The decisions of each item.
    pub items: Vec<Vec<Decision>>,
    /// The items of which a decision did not read and is left out, by index.
    pub unread: Vec<usize>,
}

/// The resolved values of one field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldResult {
    /// The field.
    pub field: String,
    /// The values: one for a Value field, many for a collection.
    pub values: Vec<Datum>,
}

/// The result of an event, for a plugin that reacts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reaction {
    /// The event type.
    pub event: String,
    /// The event ID.
    pub id: u64,
    /// The world, or empty.
    pub world: String,
    /// The input.
    pub body: Body,
    /// The resolved fields.
    pub fields: Vec<FieldResult>,
}
