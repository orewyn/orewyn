//! Conversions between the SDK's types and the bindings of the world.

use alloc::string::String;
use alloc::vec::Vec;

use super::decisions::{Modifier, Op, Step, Value};
use super::player::{PlayerJoin, PlayerLogin};
use super::status::{SampleEntry, StatusPing, StatusView};
use super::{Decision, Event, WorldEvent, WorldEventKind};
use crate::handles::PlayerHandle;
use crate::text::{Span, Text};
use crate::world::loam::plugin::types as t;
use crate::world::loam::status::ping as p;

/// An event of one of the types that the SDK knows.
#[derive(Debug, Clone, PartialEq)]
pub enum Raised {
    /// A server list request.
    StatusPing(StatusPing),
    /// A login.
    PlayerLogin(PlayerLogin),
    /// A join.
    PlayerJoin(PlayerJoin),
    /// An event that a plugin defines. The payload is that plugin's own bytes.
    Custom {
        /// The event ID.
        event: String,
        /// The payload.
        payload: Vec<u8>,
    },
}

/// The result of an event that was not cancelled, as a plugin that reacts sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct Reaction<'a, E> {
    /// The event.
    pub event: &'a E,
    /// The ID of the event in this tick.
    pub id: u64,
    /// The world of the event, empty when it has none.
    pub world: &'a str,
    pub(crate) fields: &'a [(String, Vec<Value>)],
}

impl<E: Event> Reaction<'_, E> {
    /// The resolved values of a field. A collection has many, a value field
    /// has one, and a field that no decision touched has none.
    #[must_use]
    pub fn values(&self, field: &str) -> &[Value] {
        self.fields
            .iter()
            .find(|(f, _)| f == field)
            .map_or(&[], |(_, v)| v.as_slice())
    }
}

/// A reaction before its event is typed.
#[derive(Debug, Clone, PartialEq)]
pub struct RawReaction {
    /// The event.
    pub event: Raised,
    /// The ID of the event.
    pub id: u64,
    /// The world, or empty.
    pub world: String,
    /// The resolved values of each field.
    pub fields: Vec<(String, Vec<Value>)>,
}

impl RawReaction {
    /// The typed view of this reaction, when it is about an `E`.
    #[must_use]
    pub fn typed<E: Event>(&self) -> Option<Reaction<'_, E>> {
        let event = E::from_raised(&self.event)?;
        Some(Reaction {
            event,
            id: self.id,
            world: &self.world,
            fields: &self.fields,
        })
    }
}

fn text(spans: Vec<p::Span>) -> Text {
    Text(
        spans
            .into_iter()
            .map(|s| Span {
                text: s.text,
                color: s.color,
                style: s.style,
            })
            .collect(),
    )
}

fn spans(text: Text) -> Vec<p::Span> {
    text.0
        .into_iter()
        .map(|s| p::Span {
            text: s.text,
            color: s.color,
            style: s.style,
        })
        .collect()
}

fn view(v: p::StatusView) -> StatusView {
    StatusView {
        motd: text(v.motd),
        version_name: v.version_name,
        protocol: v.protocol,
        online: v.online,
        max: v.max,
        sample: v
            .sample
            .into_iter()
            .map(|e| SampleEntry {
                name: e.name,
                uuid: e.uuid,
            })
            .collect(),
        favicon: v.favicon,
    }
}

/// The typed event of a body, or `None` for a body that the SDK does not know.
pub(crate) fn raised(event: &str, body: t::Body) -> Raised {
    match body {
        t::Body::Ping(r) => Raised::StatusPing(StatusPing {
            client_protocol: r.client_protocol,
            host: r.host,
            port: r.port,
            remote_ip: r.remote_ip,
            online: r.online,
            defaults: view(r.defaults),
        }),
        t::Body::Login(r) => Raised::PlayerLogin(PlayerLogin {
            uuid: r.uuid,
            name: r.name,
            client_protocol: r.client_protocol,
            host: r.host,
            port: r.port,
            remote_ip: r.remote_ip,
            online: r.online,
            max: r.max,
        }),
        t::Body::Join(r) => Raised::PlayerJoin(PlayerJoin {
            player: PlayerHandle::from_wit(r.player),
            uuid: r.uuid,
            name: r.name,
        }),
        t::Body::Custom(payload) => Raised::Custom {
            event: event.into(),
            payload,
        },
    }
}

pub(crate) fn world_event(e: t::WorldEvent) -> Option<WorldEvent> {
    let kind = match e.event.as_str() {
        "loam:world/player-entered" => WorldEventKind::PlayerEntered,
        "loam:world/player-left" => WorldEventKind::PlayerLeft,
        "loam:world/reset" => WorldEventKind::Reset,
        _ => return None,
    };
    Some(WorldEvent {
        kind,
        player: PlayerHandle::from_wit(e.player),
        world: e.world_name,
        other_world: e.other_world,
    })
}

fn value_in(v: t::Value) -> Value {
    match v {
        t::Value::Text(s) => Value::Text(text(s)),
        t::Value::Str(s) => Value::Str(s),
        t::Value::Int(i) => Value::Int(i),
        t::Value::Bytes(b) => Value::Bytes(b),
        t::Value::Entry(e) => Value::Entry(SampleEntry {
            name: e.name,
            uuid: e.uuid,
        }),
        t::Value::Player(h) => Value::Player(PlayerHandle::from_wit(h)),
        t::Value::Flag => Value::Flag,
    }
}

pub(crate) fn raw_reaction(r: t::Reaction) -> RawReaction {
    RawReaction {
        event: raised(&r.event, r.body),
        id: r.id,
        world: r.world_name,
        fields: r
            .fields
            .into_iter()
            .map(|f| (f.field, f.values.into_iter().map(value_in).collect()))
            .collect(),
    }
}

fn value_out(v: Value) -> t::Value {
    match v {
        Value::Text(s) => t::Value::Text(spans(s)),
        Value::Str(s) => t::Value::Str(s),
        Value::Int(i) => t::Value::Int(i),
        Value::Bytes(b) => t::Value::Bytes(b),
        Value::Entry(e) => t::Value::Entry(p::SampleEntry {
            name: e.name,
            uuid: e.uuid,
        }),
        Value::Player(h) => t::Value::Player(h.to_wit()),
        Value::Flag => t::Value::Flag,
    }
}

fn modifier_out(m: Modifier) -> t::Modifier {
    match m {
        Modifier::Plus(x) => t::Modifier::Plus(x),
        Modifier::Times(x) => t::Modifier::Times(x),
        Modifier::Clamp { low, high } => t::Modifier::Clamp(t::ClampRange { low, high }),
    }
}

fn step_out(s: Step) -> t::Step {
    match s {
        Step::Prefix(x) => t::Step::Prefix(spans(x)),
        Step::Suffix(x) => t::Step::Suffix(spans(x)),
        Step::Color(c) => t::Step::Color(c),
        Step::Replace(x) => t::Step::Replace(spans(x)),
    }
}

pub(crate) fn decision_out(d: Decision) -> t::Decision {
    let op = match d.op {
        Op::Allow => t::Op::Allow,
        Op::Cancel => t::Op::Cancel,
        Op::Override(v) => t::Op::Override(value_out(v)),
        Op::Set(v) => t::Op::Set(value_out(v)),
        Op::Modify(m) => t::Op::Modify(modifier_out(m)),
        Op::Add(v) => t::Op::Add(value_out(v)),
        Op::Remove(v) => t::Op::Remove(value_out(v)),
        Op::Transform(s) => t::Op::Transform(step_out(s)),
    };
    t::Decision {
        field: d.field.into(),
        op,
    }
}
