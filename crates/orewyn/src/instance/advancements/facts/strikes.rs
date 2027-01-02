//! The facts of blows, kills, built creatures and bolts.

use std::collections::BTreeSet;

use orewyn_shared::world::BiomeRegistry;

use super::entity::described;
use super::{distance, id, worn};
use crate::model::item::ItemData;
use crate::model::{Deed, DeedBlow, DeedEntity, Doer};
use crate::vanilla::progress::{Fact, Trigger, TriggerEvent};

fn entity(kind: &str) -> Fact {
    Fact::record([("type", id(kind))])
}

/// The blow as a condition on its type or on its killing blow reads it.
fn damage_source(blow: &DeedBlow) -> Fact {
    let behind = |kind: &Option<String>| kind.as_deref().map_or(Fact::Absent, entity);
    Fact::record([
        ("id", id(&blow.kind)),
        ("source_entity", behind(&blow.source)),
        ("direct_entity", behind(&blow.direct)),
    ])
}

/// The blow that the player struck: one that the player is the direct entity of also
/// tells what the player holds and wears.
pub(super) fn own_blow(items: &ItemData, doer: &Doer, blow: &DeedBlow) -> Fact {
    let source = damage_source(blow);
    if blow.direct.as_deref() != Some("minecraft:player") {
        return source;
    }
    let me = entity("minecraft:player").with("equipment", worn(items, &doer.equipment));
    source.with("direct_entity", me)
}

/// A blow for the one who struck `struck` with it, or for the one who was hit.
fn hit(
    event: impl Fn(Trigger) -> TriggerEvent,
    source: Fact,
    struck: Option<Fact>,
    (dealt, taken, blocked): (f32, f32, bool),
) -> TriggerEvent {
    let by = source.get("source_entity").cloned();
    let damage = Fact::record([
        ("dealt", Fact::Number(dealt.into())),
        ("taken", Fact::Number(taken.into())),
        ("blocked", Fact::Bool(blocked)),
        ("source_entity", by.unwrap_or(Fact::Absent)),
        ("type", source),
    ]);
    match struck {
        Some(struck) => event(Trigger::PlayerHurtEntity)
            .with("damage", damage)
            .with("entity", struck),
        None => event(Trigger::EntityHurtPlayer).with("damage", damage),
    }
}

/// A kill by arrows, with the kinds of the victims counted.
fn arrow_kill(event: TriggerEvent, victims: &[String], crossbow: bool) -> TriggerEvent {
    let weapon = if crossbow {
        "minecraft:crossbow"
    } else {
        "minecraft:bow"
    };
    let kinds: BTreeSet<&String> = victims.iter().collect();
    let weapon = Fact::record([("id", id(weapon)), ("count", Fact::Number(1.0))]);
    let count = u32::try_from(kinds.len()).unwrap_or(u32::MAX);
    event
        .with(
            "victims",
            Fact::List(victims.iter().map(|v| entity(v)).collect()),
        )
        .with("unique_entity_types", Fact::Number(count.into()))
        .with("fired_from_weapon", weapon)
}

/// A projectile that hit a target block.
fn target(
    event: TriggerEvent,
    doer: &Doer,
    strength: u8,
    projectile: &str,
    at: [f64; 3],
) -> TriggerEvent {
    let projectile = entity(projectile).with("distance", distance(doer.at.position, at));
    event
        .with("signal_strength", Fact::Number(strength.into()))
        .with("projectile", projectile)
}

/// One event for each bystander, as a condition on `bystander` holds when any one meets it,
/// and one with none.
fn lightning(
    event: &TriggerEvent,
    doer: &Doer,
    bolt: [f64; 3],
    fires: u32,
    bystanders: &[String],
) -> Vec<TriggerEvent> {
    let lightning = entity("minecraft:lightning_bolt")
        .with("distance", distance(doer.at.position, bolt))
        .with("blocks_set_on_fire", Fact::Number(fires.into()));
    let event = event.clone().with("lightning", lightning);
    let mut events = vec![event.clone().with("bystander", Fact::Absent)];
    events.extend(
        bystanders
            .iter()
            .map(|b| event.clone().with("bystander", entity(b))),
    );
    events
}

/// A blow that the player struck, or took when nothing was struck.
fn blow_hit(
    biomes: &BiomeRegistry,
    items: &ItemData,
    event: &impl Fn(Trigger) -> TriggerEvent,
    doer: &Doer,
    struck: Option<&DeedEntity>,
    blow: &DeedBlow,
    amounts: (f32, f32, bool),
) -> TriggerEvent {
    let source = match struck {
        Some(_) => own_blow(items, doer, blow),
        None => damage_source(blow),
    };
    let struck = struck.map(|s| described(biomes, items, doer, s));
    hit(event, source, struck, amounts)
}

/// The events of a blow, a kill, a built creature or a bolt.
pub(super) fn events(
    biomes: &BiomeRegistry,
    items: &ItemData,
    event: &impl Fn(Trigger) -> TriggerEvent,
    doer: &Doer,
    deed: &Deed,
) -> Vec<TriggerEvent> {
    match deed {
        Deed::Hit {
            struck,
            dealt,
            taken,
            blocked,
            blow,
        } => {
            let struck = struck.as_deref();
            let amounts = (*dealt, *taken, *blocked);
            vec![blow_hit(biomes, items, event, doer, struck, blow, amounts)]
        }
        Deed::Killed { victim, blow } => vec![
            event(Trigger::PlayerKilledEntity)
                .with("entity", described(biomes, items, doer, victim))
                .with("killing_blow", own_blow(items, doer, blow)),
        ],
        Deed::KilledByPlayer(blow) => vec![
            event(Trigger::EntityKilledPlayer)
                .with("entity", entity("minecraft:player"))
                .with("killing_blow", damage_source(blow)),
        ],
        Deed::KilledByArrow { victims, crossbow } => {
            let event = event(Trigger::KilledByArrow);
            vec![arrow_kill(event, victims, *crossbow)]
        }
        Deed::Speared { count } => {
            vec![event(Trigger::SpearMobs).with("count", Fact::Number(f64::from(*count)))]
        }
        Deed::HitTarget {
            strength,
            projectile,
            at,
        } => {
            let event = event(Trigger::TargetHit);
            vec![target(event, doer, *strength, projectile, *at)]
        }
        Deed::Summoned(kind) => {
            vec![event(Trigger::SummonedEntity).with("entity", entity(kind))]
        }
        Deed::LightningStrike {
            bolt,
            blocks_set_on_fire,
            bystanders,
        } => {
            let event = event(Trigger::LightningStrike);
            lightning(&event, doer, *bolt, *blocks_set_on_fire, bystanders)
        }
        Deed::ChanneledLightning { victims } => {
            let victims = victims.iter().map(|v| entity(v)).collect();
            vec![event(Trigger::ChanneledLightning).with("victims", Fact::List(victims))]
        }
        _ => Vec::new(),
    }
}
