//! The event types of the pipeline, between the kernel and the WIT records.

use loam_contracts::Handle;
use loam_kernel::events::wire::{
    ApplyRequest, Batch, BatchDecisions, Body, ClientEvent, Datum, Decision, FieldResult, Modifier,
    Op, Reaction, Step,
};
use loam_model::{ClientAction, SampleEntry};
use uuid::Uuid;

use super::{request_to_wit, sample_to_wit, text_from_wit, text_to_wit};
use crate::bindings::host::types::handles::PlayerHandle;
use crate::bindings::loam::player::events as pe;
use crate::bindings::loam::plugin::types as wit;

fn handle_to_wit(h: Handle) -> PlayerHandle {
    PlayerHandle {
        slot: h.slot,
        generation: h.generation,
    }
}

fn datum_to_wit(d: &Datum) -> wit::Value {
    match d {
        Datum::Text(t) => wit::Value::Text(text_to_wit(t)),
        Datum::Str(s) => wit::Value::Str(s.clone()),
        Datum::Int(i) => wit::Value::Int(*i),
        Datum::Bytes(b) => wit::Value::Bytes(b.clone()),
        Datum::Entry(e) => wit::Value::Entry(sample_to_wit(e)),
        Datum::Player(h) => wit::Value::Player(handle_to_wit(*h)),
        Datum::Flag => wit::Value::Flag,
    }
}

fn datum_from_wit(v: wit::Value) -> Datum {
    match v {
        wit::Value::Text(t) => Datum::Text(text_from_wit(t)),
        wit::Value::Str(s) => Datum::Str(s),
        wit::Value::Int(i) => Datum::Int(i),
        wit::Value::Bytes(b) => Datum::Bytes(b),
        wit::Value::Entry(e) => Datum::Entry(SampleEntry {
            name: e.name,
            uuid: e.uuid.parse().unwrap_or(Uuid::nil()),
        }),
        wit::Value::Player(h) => Datum::Player(Handle {
            slot: h.slot,
            generation: h.generation,
        }),
        wit::Value::Flag => Datum::Flag,
    }
}

fn client_to_wit(c: &ClientEvent) -> pe::ClientEvent {
    let action = match &c.action {
        ClientAction::Move(m) => pe::ClientAction::Movement(pe::Movement {
            position: m.position.map(|[x, y, z]| pe::Position { x, y, z }),
            rotation: m.rotation.map(|[yaw, pitch]| pe::Rotation { yaw, pitch }),
            on_ground: m.on_ground,
            horizontal_collision: m.horizontal_collision,
        }),
        ClientAction::Pong(id) => pe::ClientAction::Pong(*id),
        ClientAction::MenuClick(m) => pe::ClientAction::MenuClick(pe::MenuClick {
            plugin: m.menu.plugin.clone(),
            menu: m.menu.number,
            slot: m.slot,
            button: m.button,
            shift: m.shift,
        }),
        ClientAction::MenuClosed(m) => pe::ClientAction::MenuClosed(pe::MenuClosed {
            plugin: m.plugin.clone(),
            menu: m.number,
        }),
        // Not an event: the kernel never raises it.
        ClientAction::Confirmed(_) => pe::ClientAction::Pong(0),
    };
    pe::ClientEvent {
        player: handle_to_wit(c.player),
        seq: c.seq,
        action,
    }
}

fn body_to_wit(b: &Body) -> wit::Body {
    match b {
        Body::Ping(r) => wit::Body::Ping(request_to_wit(r)),
        Body::Login(l) => wit::Body::Login(pe::LoginRequest {
            uuid: l.profile.uuid.to_string(),
            name: l.profile.name.clone(),
            client_protocol: l.connection.protocol,
            host: l.connection.host.clone(),
            port: l.connection.port,
            remote_ip: l.connection.remote_ip.to_string(),
            online: l.online,
            max: l.max,
        }),
        Body::Join(j) => wit::Body::Join(pe::JoinRequest {
            player: handle_to_wit(j.player),
            uuid: j.profile.uuid.to_string(),
            name: j.profile.name.clone(),
        }),
        Body::Client(c) => wit::Body::Client(client_to_wit(c)),
        Body::Custom(p) => wit::Body::Custom(p.clone()),
        // A world event reaches plugins as a `world-event`, not as a body.
        Body::World(_) => wit::Body::Custom(Vec::new()),
    }
}

pub(super) fn batch_to_wit(b: &Batch) -> wit::Batch {
    wit::Batch {
        event: b.event.clone(),
        items: b
            .items
            .iter()
            .map(|i| wit::EventItem {
                id: i.id,
                world_name: i.world.clone(),
                body: body_to_wit(&i.body),
            })
            .collect(),
    }
}

fn fields_to_wit(f: &[FieldResult]) -> Vec<wit::FieldResult> {
    f.iter()
        .map(|f| wit::FieldResult {
            field: f.field.clone(),
            values: f.values.iter().map(datum_to_wit).collect(),
        })
        .collect()
}

pub(super) fn reaction_to_wit(r: &Reaction) -> wit::Reaction {
    wit::Reaction {
        event: r.event.clone(),
        id: r.id,
        world_name: r.world.clone(),
        body: body_to_wit(&r.body),
        fields: fields_to_wit(&r.fields),
    }
}

pub(super) fn apply_to_wit(a: &ApplyRequest) -> wit::ApplyRequest {
    wit::ApplyRequest {
        event: a.event.clone(),
        id: a.id,
        world_name: a.world.clone(),
        payload: a.payload.clone(),
        fields: fields_to_wit(&a.fields),
    }
}

fn step_from_wit(s: wit::Step) -> Step {
    match s {
        wit::Step::Prefix(t) => Step::Prefix(text_from_wit(t)),
        wit::Step::Suffix(t) => Step::Suffix(text_from_wit(t)),
        wit::Step::Color(c) => Step::Color(c),
        wit::Step::Replace(t) => Step::Replace(text_from_wit(t)),
    }
}

fn op_from_wit(op: wit::Op) -> Op {
    match op {
        wit::Op::Allow => Op::Allow,
        wit::Op::Cancel => Op::Cancel,
        wit::Op::Override(v) => Op::Override(datum_from_wit(v)),
        wit::Op::Set(v) => Op::Set(datum_from_wit(v)),
        wit::Op::Modify(wit::Modifier::Plus(x)) => Op::Modify(Modifier::Plus(x)),
        wit::Op::Modify(wit::Modifier::Times(x)) => Op::Modify(Modifier::Times(x)),
        wit::Op::Modify(wit::Modifier::Clamp(c)) => Op::Modify(Modifier::Clamp(c.low, c.high)),
        wit::Op::Add(v) => Op::Add(datum_from_wit(v)),
        wit::Op::Remove(v) => Op::Remove(datum_from_wit(v)),
        wit::Op::Transform(s) => Op::Transform(step_from_wit(s)),
    }
}

pub(super) fn decided_from_wit(b: wit::BatchDecisions) -> BatchDecisions {
    BatchDecisions {
        event: b.event,
        items: b
            .items
            .into_iter()
            .map(|i| {
                i.decisions
                    .into_iter()
                    .map(|d| Decision {
                        field: d.field,
                        op: op_from_wit(d.op),
                    })
                    .collect()
            })
            .collect(),
    }
}
