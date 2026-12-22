//! What crosses the plugin boundary for events, in neutral types. The
//! plugin host maps them to the WIT records of `loam:plugin`.

use loam_contracts::Handle;
use loam_model::{ClientAction, ConnectionInfo, PlayerProfile, SampleEntry, StatusRequest, Text};
use loam_plugin::DecisionKind;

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
    /// For `loam:player/command`: the declaration of a plugin that the line
    /// matched; `None` for a built-in command and for other events.
    pub command: Option<CommandCall>,
}

/// A command of a plugin that matched a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandCall {
    /// The declaration, as the plugin wrote it.
    pub pattern: String,
    /// One value for each argument of the declaration, in its order.
    pub args: Vec<CommandValue>,
}

/// The value of an argument of a command.
#[derive(Debug, Clone, PartialEq)]
pub enum CommandValue {
    /// A word, a choice or the rest of the line.
    Text(String),
    /// A whole number.
    Int(i32),
    /// `true` or `false`.
    Bool(bool),
    /// The players that a name or a selector means, at least one.
    Players(Vec<Handle>),
    /// A point, with `~` already counted from the sender.
    Position([f64; 3]),
}

// A position is a finite number plus a finite number, never `NaN`.
impl Eq for CommandValue {}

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
    /// The payload of an event that a plugin defines.
    Custom(Vec<u8>),
    /// A world event; it has no field and reaches react handlers only.
    World(crate::plugin::WorldEvent),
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
