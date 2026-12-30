//! Conversions between the SDK's types and the bindings of the world.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use super::client::{client, console};
use super::decisions::Value;
use super::player::{PlayerJoin, PlayerLogin, PlayerSwitch};
use super::status::{SampleEntry, StatusPing, StatusView};
pub(crate) use super::world_events::world_event;
use super::{Event, Raised};
use crate::Uuid;
use crate::handles::PlayerHandle;
use crate::text::{Span, Text};
use crate::world::orewyn::plugin::types as t;
use crate::world::orewyn::status::ping as p;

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
    /// The values of a field: many in a collection, one in a value, none if nothing set it.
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
                extra: s
                    .extra
                    .and_then(|b| crate::text::wire::read_parts(&b))
                    .map(Box::new),
                text: s.text,
                color: s.color,
                style: s.style,
            })
            .collect(),
    )
}

pub(super) fn spans(text: Text) -> Vec<p::Span> {
    text.0
        .into_iter()
        .map(|s| p::Span {
            extra: s.extra.as_deref().map(crate::text::wire::parts),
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
                uuid: Uuid::sent(&e.uuid),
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
            uuid: Uuid::sent(&r.uuid),
            name: r.name,
            client_protocol: r.client_protocol,
            host: r.host,
            port: r.port,
            remote_ip: r.remote_ip,
            online: r.online,
            max: r.max,
            cookies: r.cookies.into_iter().map(|c| (c.key, c.data)).collect(),
        }),
        t::Body::Switch(r) => Raised::PlayerSwitch(PlayerSwitch {
            uuid: Uuid::sent(&r.uuid),
            name: r.name,
            from: r.from,
            to: r.to,
            same_registries: r.same_registries,
        }),
        t::Body::Join(r) => Raised::PlayerJoin(PlayerJoin {
            player: PlayerHandle::from_wit(r.player),
            uuid: Uuid::sent(&r.uuid),
            name: r.name,
        }),
        t::Body::Client(c) => client(c),
        t::Body::Console(c) => console(c),
        // A name that this SDK does not know stays readable by its name.
        t::Body::Block(b) => super::block::block(event, &b).unwrap_or_else(|| Raised::Custom {
            event: event.into(),
            payload: Vec::new(),
        }),
        t::Body::Portal(t) => super::portal::portal(t),
        t::Body::Lightning(s) => super::lightning::lightning(&s),
        t::Body::Gateway(g) => super::gateway::gateway(g),
        t::Body::Death(r) => super::life::death(r),
        t::Body::Respawn(r) => super::life::respawn(r),
        t::Body::Sleep(r) => super::rest::sleep(r),
        t::Body::Wake(r) => super::rest::wake(r),
        t::Body::RespawnPoint(r) => super::rest::respawn_point(r),
        t::Body::Damage(d) => super::damage::damage(d),
        t::Body::DropItem(r) => super::item::drop_item(r),
        t::Body::PickupItem(r) => super::item::pickup_item(r),
        t::Body::EffectChange(r) => super::effect::change(r),
        t::Body::ConsumeItem(r) => super::item::consume_item(r),
        t::Body::DamageItem(r) => super::item::damage_item(r),
        t::Body::BreakBlock(r) => super::build::break_block(r),
        t::Body::PlaceBlock(r) => super::build::place_block(r),
        t::Body::Change(r) => super::change::change(r),
        t::Body::UseBucket(r) => super::use_item::use_bucket(r),
        t::Body::Ignite(r) => super::use_item::ignite(r),
        t::Body::UseItemOnBlock(r) => super::use_item::use_item_on_block(r),
        t::Body::Act(a) => super::act_wit::act(a),
        t::Body::LeashEntity(r) => super::entity_acts::leash(r),
        t::Body::UnleashEntity(r) => super::entity_acts::unleash(r),
        t::Body::ShearEntity(r) => super::entity_acts::shear(r),
        t::Body::Fish(r) => super::entity_acts::fish(r),
        t::Body::Shoot(r) => super::entity_acts::shoot(r),
        t::Body::ProjectileHit(r) => super::entity_acts::projectile_hit(r),
        t::Body::EditStand(r) => super::entity_acts::edit_stand(r),
        t::Body::BreakEntity(r) => super::entity_acts::break_entity(r),
        t::Body::BreakHanging(r) => super::entity_acts::break_hanging(r),
        t::Body::PlaceHanging(r) => super::entity_acts::place_hanging(r),
        t::Body::EntityDamage(r) => super::mob::damage(r),
        t::Body::EntityDeath(r) => super::mob::death(r),
        t::Body::Custom(payload) => super::custom::custom(event, payload),
    }
}

fn value_in(v: t::Value) -> Value {
    match v {
        t::Value::Text(s) => Value::Text(text(s)),
        t::Value::Str(s) => Value::Str(s),
        t::Value::Int(i) => Value::Int(i),
        t::Value::Bytes(b) => Value::Bytes(b),
        t::Value::Entry(e) => Value::Entry(SampleEntry {
            name: e.name,
            uuid: Uuid::sent(&e.uuid),
        }),
        t::Value::Player(h) => Value::Player(PlayerHandle::from_wit(h)),
        t::Value::Flag => Value::Flag,
        t::Value::Strings(s) => Value::Strings(s),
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
