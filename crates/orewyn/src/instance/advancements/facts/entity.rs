//! The facts of an entity that a deed is about.

use orewyn_shared::world::BiomeRegistry;

use super::stack::held;
use super::{SLOTS, distance, id, place};
use crate::model::item::ItemData;
use crate::model::{Deed, DeedEntity, Doer};
use crate::vanilla::progress::{Fact, Trigger, TriggerEvent};

/// `entity` as a condition reads it, with how far it is from the player.
pub(super) fn described(
    biomes: &BiomeRegistry,
    items: &ItemData,
    doer: &Doer,
    entity: &DeedEntity,
) -> Fact {
    let worn = SLOTS
        .into_iter()
        .zip(&entity.equipment)
        .map(|(slot, stack)| (slot, held(items, stack.as_ref())));
    let fact = Fact::record([
        ("type", id(&entity.kind)),
        ("location", place(biomes, &entity.at)),
        ("distance", distance(doer.at.position, entity.at.position)),
        ("equipment", Fact::record(worn)),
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

/// Two animals of a type had a baby of it.
fn bred(event: TriggerEvent, kind: &str) -> TriggerEvent {
    let animal = || Fact::record([("type", id(kind))]);
    event
        .with("parent", animal())
        .with("partner", animal())
        .with("child", animal())
}

/// The event of a deed with animals: a baby of two, or a taming.
pub(super) fn animals(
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
        _ => Vec::new(),
    }
}
