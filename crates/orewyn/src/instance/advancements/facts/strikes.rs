//! The facts of blows, kills, built creatures and bolts.

use super::{distance, id};
use crate::model::{Deed, Doer};
use crate::vanilla::progress::{Fact, Trigger, TriggerEvent};

/// A blow between players, for the one who struck it or the one who was hit.
fn hit(
    event: impl Fn(Trigger) -> TriggerEvent,
    struck: bool,
    dealt: f32,
    taken: f32,
) -> TriggerEvent {
    let damage = Fact::record([
        ("dealt", Fact::Number(dealt.into())),
        ("taken", Fact::Number(taken.into())),
    ]);
    if struck {
        let entity = Fact::record([("type", id("minecraft:player"))]);
        event(Trigger::PlayerHurtEntity)
            .with("damage", damage)
            .with("entity", entity)
    } else {
        event(Trigger::EntityHurtPlayer).with("damage", damage)
    }
}

fn entity(kind: &str) -> Fact {
    Fact::record([("type", id(kind))])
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

/// The events of a blow, a kill, a built creature or a bolt.
pub(super) fn events(
    event: &impl Fn(Trigger) -> TriggerEvent,
    doer: &Doer,
    deed: &Deed,
) -> Vec<TriggerEvent> {
    match deed {
        Deed::Hit {
            struck,
            dealt,
            taken,
        } => vec![hit(event, *struck, *dealt, *taken)],
        Deed::Killed(kind) => {
            vec![event(Trigger::PlayerKilledEntity).with("entity", entity(kind))]
        }
        Deed::KilledByPlayer => {
            let killer = entity("minecraft:player");
            vec![event(Trigger::EntityKilledPlayer).with("entity", killer)]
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
