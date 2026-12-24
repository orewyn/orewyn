//! What crosses the plugin boundary for events, in neutral types. The
//! plugin host maps them to the WIT records of `orewyn:plugin`.

use crate::model::{ClientAction, ConnectionInfo, PlayerProfile, SampleEntry, StatusRequest, Text};
use crate::plugin::DecisionKind;
use crate::plugin::contracts::Handle;

pub use super::command_call::{CommandCall, CommandValue};
pub use super::damage_call::DamageCall;
pub use super::portal_call::{PortalKind, PortalTravel};

/// The value of a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Datum {
    /// Styled text.
    Text(Text),
    /// A string.
    Str(String),
    /// An integer.
    Int(i64),
    /// Bytes.
    Bytes(Vec<u8>),
    /// A server list sample line.
    Entry(SampleEntry),
    /// A player. The host checks it again when it applies a decision.
    Player(Handle),
    /// A yes with no value.
    Flag,
}

/// One step of a text pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Text before the input.
    Prefix(Text),
    /// Text after the input.
    Suffix(Text),
    /// Colours every span of the input.
    Color(String),
    /// Throws the input away.
    Replace(Text),
}

/// A change of a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Modifier {
    /// Add.
    Plus(f64),
    /// Multiply.
    Times(f64),
    /// Limit to a range.
    Clamp(f64, f64),
}

/// A decision with its payload.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// Removes the Cancels of lower bands.
    Allow,
    /// Stops the event.
    Cancel,
    /// The final value.
    Override(Datum),
    /// The base value.
    Set(Datum),
    /// A change of a number.
    Modify(Modifier),
    /// An element for a collection.
    Add(Datum),
    /// Takes an element out of a collection.
    Remove(Datum),
    /// A step of a pipeline.
    Transform(Step),
}

impl Op {
    /// The kind that a manifest declares for this decision.
    #[must_use]
    pub const fn kind(&self) -> DecisionKind {
        match self {
            Self::Allow => DecisionKind::Allow,
            Self::Cancel => DecisionKind::Cancel,
            Self::Override(_) => DecisionKind::Override,
            Self::Set(_) => DecisionKind::Set,
            Self::Modify(_) => DecisionKind::Modify,
            Self::Add(_) => DecisionKind::Add,
            Self::Remove(_) => DecisionKind::Remove,
            Self::Transform(_) => DecisionKind::Transform,
        }
    }
}

/// A decision for one field.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// The field.
    pub field: String,
    /// What the plugin decided.
    pub op: Op,
}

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
    /// What it did.
    pub action: ClientAction,
    /// For `orewyn:player/command`: the declaration of a plugin that the line
    /// matched; `None` for a built-in command and for other events.
    pub command: Option<CommandCall>,
    /// For `orewyn:player/attack`: who is hit.
    pub target: Option<Handle>,
}

/// A command of a plugin that standard input or RCON ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsoleCommand {
    /// What the plugin answers to.
    pub console: u32,
    /// The line without its `/`.
    pub line: String,
    /// The declaration that matched.
    pub call: Option<CommandCall>,
}

/// What a block event carries (`orewyn:block/flow`, `spread` and `grow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockChange {
    /// The block that causes the change.
    pub from: [i32; 3],
    /// The states to set, all or none; the event names the first.
    pub blocks: Vec<([i32; 3], u32)>,
    /// The state at the first position when the change was raised.
    pub was: u32,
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
    /// Something a client did.
    Client(ClientEvent),
    /// A command of the console or RCON.
    Console(ConsoleCommand),
    /// A block that is about to change by itself.
    Block(BlockChange),
    /// A player about to travel through a portal.
    Portal(PortalTravel),
    /// A player about to be hurt.
    Damage(DamageCall),
    /// The payload of an event that a plugin defines.
    Custom(Vec<u8>),
    /// A world event; it has no field and reaches react handlers only.
    World(crate::kernel::plugin::WorldEvent),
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

/// The call of an apply hook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyRequest {
    /// The event type.
    pub event: String,
    /// The event ID.
    pub id: u64,
    /// The world, or empty.
    pub world: String,
    /// The payload of the event.
    pub payload: Vec<u8>,
    /// The resolved fields.
    pub fields: Vec<FieldResult>,
}

/// The answer of an apply hook.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Verdict {
    /// The check that failed, by name; `None` if the result stands.
    pub failed_check: Option<String>,
}
