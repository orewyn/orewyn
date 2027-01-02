//! The facts of an entity that a deed is about.

use orewyn_shared::world::BiomeRegistry;

use super::{distance, id, item, place, worn};
use crate::model::item::ItemData;
use crate::model::{Deed, DeedEntity, DeedVehicle, Doer, Handover};
use crate::vanilla::progress::{Fact, Trigger, TriggerEvent};

/// `entity` as a condition reads it, with how far it is from the player.
pub(super) fn described(
    biomes: &BiomeRegistry,
    items: &ItemData,
    doer: &Doer,
    entity: &DeedEntity,
) -> Fact {
    let fact = Fact::record([
        ("type", id(&entity.kind)),
        ("location", place(biomes, &entity.at)),
        ("distance", distance(doer.at.position, entity.at.position)),
        ("equipment", worn(items, &entity.equipment)),
        (
            "flags",
            Fact::record([("is_baby", Fact::Bool(entity.baby))]),
        ),
    ]);
    let Some(variant) = &entity.variant else {
        return fact;
    };
    // The component is named after the type: `minecraft:cat/variant`.
    let component = format!("{}/variant", entity.kind);
    let variant = Fact::Text(variant.clone().into());
    fact.with("components", Fact::record([(component, variant)]))
}

/// The vehicle as a condition on `vehicle` and its `passenger` reads it.
pub(super) fn vehicle(vehicle: &DeedVehicle) -> Fact {
    let riders = vehicle.passengers.iter();
    let riders = riders.map(|kind| Fact::record([("type", id(kind))]));
    Fact::record([
        ("type", id(&vehicle.kind)),
        ("passenger", Fact::List(riders.collect())),
    ])
}

/// Two animals of a type had a baby of it.
fn bred(event: TriggerEvent, kind: &str) -> TriggerEvent {
    let animal = || Fact::record([("type", id(kind))]);
    event
        .with("parent", animal())
        .with("partner", animal())
        .with("child", animal())
}

/// The event of a deed with creatures: a baby of two, a taming, or an item passed.
pub(super) fn creatures(
    biomes: &BiomeRegistry,
    items: &ItemData,
    event: &impl Fn(Trigger) -> TriggerEvent,
    doer: &Doer,
    deed: &Deed,
) -> Vec<TriggerEvent> {
    match deed {
        Deed::BredAnimals(kind) => vec![bred(event(Trigger::BredAnimals), kind)],
        Deed::TamedAnimal(tamed) => {
            let tamed = described(biomes, items, doer, tamed);
            vec![event(Trigger::TameAnimal).with("entity", tamed)]
        }
        Deed::Handover {
            how,
            entity,
            item: stack,
        } => {
            let trigger = match how {
                Handover::Used => Trigger::PlayerInteractedWithEntity,
                Handover::ToEntity => Trigger::ThrownItemPickedUpByEntity,
                Handover::ToPlayer => Trigger::ThrownItemPickedUpByPlayer,
            };
            let entity = described(biomes, items, doer, entity);
            vec![
                event(trigger)
                    .with("entity", entity)
                    .with("item", item(items, stack)),
            ]
        }
        _ => Vec::new(),
    }
}
