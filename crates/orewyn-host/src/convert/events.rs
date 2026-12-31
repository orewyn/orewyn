//! The event types of the pipeline, between the kernel and the WIT records.

use super::life::{life_to_wit, mob_death_to_wit};
use crate::kernel::events::wire::{
    ApplyRequest, Batch, BatchDecisions, Body, Datum, Decision, FieldResult, Modifier, Op,
    Reaction, Step,
};
use crate::model::SampleEntry;
use crate::plugin::contracts::Handle;
use uuid::Uuid;

use super::act_events::act_to_wit;
use super::build_events::build_to_wit;
use super::changes::change_to_wit;
use super::client::{
    block_to_wit, client_to_wit, console_to_wit, gateway_to_wit, hit_to_wit, lightning_to_wit,
    portal_to_wit,
};
use super::effect_events::effect_to_wit;
use super::entity_act_events::entity_act_to_wit;
use super::item_events::item_to_wit;
use super::rest::rest_to_wit;
use super::{request_to_wit, sample_to_wit, text_from_wit, text_to_wit};
use crate::plugin::host::bindings::host::types::handles::PlayerHandle;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

pub(super) fn handle_to_wit(h: Handle) -> PlayerHandle {
    PlayerHandle {
        slot: h.slot,
        generation: h.generation,
    }
}

pub(super) fn drops_to_wit(drops: Vec<(String, u32)>) -> Vec<pe::BlockDrop> {
    let each = drops.into_iter();
    each.map(|(item, count)| pe::BlockDrop { item, count })
        .collect()
}

fn datum_to_wit(d: Datum) -> wit::Value {
    match d {
        Datum::Text(t) => wit::Value::Text(text_to_wit(&t)),
        Datum::Str(s) => wit::Value::Str(s),
        Datum::Int(i) => wit::Value::Int(i),
        Datum::Bytes(b) => wit::Value::Bytes(b),
        Datum::Entry(e) => wit::Value::Entry(sample_to_wit(&e)),
        Datum::Player(h) => wit::Value::Player(handle_to_wit(h)),
        Datum::Flag => wit::Value::Flag,
        Datum::Strings(s) => wit::Value::Strings(s),
    }
}

fn datum_from_wit(v: wit::Value) -> Result<Datum, String> {
    Ok(match v {
        wit::Value::Text(t) => Datum::Text(text_from_wit(t)?),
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
        wit::Value::Strings(s) => Datum::Strings(s),
    })
}

fn body_to_wit(b: Body) -> wit::Body {
    match b {
        Body::Ping(r) => wit::Body::Ping(request_to_wit(&r)),
        Body::Switch(s) => wit::Body::Switch(pe::SwitchRequest {
            uuid: s.profile.uuid.to_string(),
            name: s.profile.name,
            from: s.from,
            to: s.to,
            same_registries: s.same_registries,
        }),
        Body::Login(l) => wit::Body::Login(pe::LoginRequest {
            uuid: l.profile.uuid.to_string(),
            name: l.profile.name,
            client_protocol: l.connection.protocol,
            host: l.connection.host,
            port: l.connection.port,
            remote_ip: l.connection.remote_ip.to_string(),
            online: l.online,
            max: l.max,
            cookies: l
                .cookies
                .into_iter()
                .map(|(key, data)| pe::LoginCookie { key, data })
                .collect(),
        }),
        Body::Join(j) => wit::Body::Join(pe::JoinRequest {
            player: handle_to_wit(j.player),
            uuid: j.profile.uuid.to_string(),
            name: j.profile.name,
        }),
        Body::Client(c) => wit::Body::Client(client_to_wit(&c)),
        Body::Console(c) => wit::Body::Console(console_to_wit(&c)),
        Body::Block(b) => wit::Body::Block(block_to_wit(&b)),
        Body::Portal(p) => wit::Body::Portal(portal_to_wit(&p)),
        Body::Lightning(c) => wit::Body::Lightning(lightning_to_wit(&c)),
        Body::Gateway(c) => wit::Body::Gateway(gateway_to_wit(c)),
        Body::Rest(call) => rest_to_wit(&call),
        Body::Life(call) => life_to_wit(&call),
        Body::Change(call) => change_to_wit(&call),
        Body::Item(call) => item_to_wit(&call),
        Body::Act(call) => act_to_wit(&call),
        Body::Build(call) => build_to_wit(&call),
        Body::EntityAct(call) => entity_act_to_wit(call),
        Body::Damage(d) => hit_to_wit(d),
        Body::MobDeath(call) => mob_death_to_wit(call),
        Body::Effect(call) => effect_to_wit(&call),
        Body::Custom(p) => wit::Body::Custom(p),
        // A world event reaches plugins as a `world-event`, not as a body.
        Body::World(_) => wit::Body::Custom(Vec::new()),
    }
}

pub(super) fn batch_to_wit(b: Batch) -> wit::Batch {
    wit::Batch {
        event: b.event,
        items: b
            .items
            .into_iter()
            .map(|i| wit::EventItem {
                id: i.id,
                world_name: i.world,
                body: body_to_wit(i.body),
            })
            .collect(),
    }
}

fn fields_to_wit(f: Vec<FieldResult>) -> Vec<wit::FieldResult> {
    f.into_iter()
        .map(|f| wit::FieldResult {
            field: f.field,
            values: f.values.into_iter().map(datum_to_wit).collect(),
        })
        .collect()
}

pub(super) fn reaction_to_wit(r: Reaction) -> wit::Reaction {
    wit::Reaction {
        event: r.event,
        id: r.id,
        world_name: r.world,
        body: body_to_wit(r.body),
        fields: fields_to_wit(r.fields),
    }
}

pub(super) fn apply_to_wit(a: ApplyRequest) -> wit::ApplyRequest {
    wit::ApplyRequest {
        event: a.event,
        id: a.id,
        world_name: a.world,
        payload: a.payload,
        fields: fields_to_wit(a.fields),
    }
}

fn step_from_wit(s: wit::Step) -> Result<Step, String> {
    Ok(match s {
        wit::Step::Prefix(t) => Step::Prefix(text_from_wit(t)?),
        wit::Step::Suffix(t) => Step::Suffix(text_from_wit(t)?),
        wit::Step::Color(c) => Step::Color(c),
        wit::Step::Replace(t) => Step::Replace(text_from_wit(t)?),
    })
}

fn op_from_wit(op: wit::Op) -> Result<Op, String> {
    Ok(match op {
        wit::Op::Allow => Op::Allow,
        wit::Op::Cancel => Op::Cancel,
        wit::Op::Override(v) => Op::Override(datum_from_wit(v)?),
        wit::Op::Set(v) => Op::Set(datum_from_wit(v)?),
        wit::Op::Modify(wit::Modifier::Plus(x)) => Op::Modify(Modifier::Plus(x)),
        wit::Op::Modify(wit::Modifier::Times(x)) => Op::Modify(Modifier::Times(x)),
        wit::Op::Modify(wit::Modifier::Clamp(c)) => Op::Modify(Modifier::Clamp(c.low, c.high)),
        wit::Op::Add(v) => Op::Add(datum_from_wit(v)?),
        wit::Op::Remove(v) => Op::Remove(datum_from_wit(v)?),
        wit::Op::Transform(s) => Op::Transform(step_from_wit(s)?),
    })
}

/// The decisions of one batch. A decision that does not read is left out,
/// and why goes to `refused`.
pub(super) fn decided_from_wit(
    b: wit::BatchDecisions,
    refused: &mut Vec<String>,
) -> BatchDecisions {
    let mut unread = Vec::new();
    let mut one = |at: usize, d: wit::Decision| match op_from_wit(d.op) {
        Ok(op) => Some(Decision { field: d.field, op }),
        Err(why) => {
            refused.push(format!("`{}`: {why}", d.field));
            unread.push(at);
            None
        }
    };
    let items = b.items.into_iter().enumerate();
    let items = items
        .map(|(at, i)| {
            let decisions = i.decisions.into_iter();
            decisions.filter_map(|d| one(at, d)).collect()
        })
        .collect();
    BatchDecisions {
        event: b.event,
        items,
        unread,
    }
}
