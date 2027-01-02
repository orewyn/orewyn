//! The facts of what a player does with items: buckets, rods, tools, beacons, loot and
//! recipes.

use super::{id, item};
use crate::model::Deed;
use crate::model::item::ItemData;
use crate::vanilla::progress::{Fact, Trigger, TriggerEvent};

/// The events of a deed with an item.
pub(super) fn events(
    data: &ItemData,
    event: &impl Fn(Trigger) -> TriggerEvent,
    deed: &Deed,
) -> Vec<TriggerEvent> {
    let one = |trigger, key, fact| vec![event(trigger).with(key, fact)];
    match deed {
        Deed::ConsumedItem(stack) => one(Trigger::ConsumeItem, "item", item(data, stack)),
        Deed::FilledBucket(stack) => one(Trigger::FilledBucket, "item", item(data, stack)),
        Deed::Fished { rod, item: caught } => {
            let hooked = event(Trigger::FishingRodHooked).with("rod", item(data, rod));
            vec![match caught {
                Some(caught) => hooked.with("item", item(data, caught)),
                None => hooked,
            }]
        }
        Deed::Durability {
            item: tool,
            left,
            delta,
        } => vec![
            event(Trigger::ItemDurabilityChanged)
                .with("item", item(data, tool))
                .with("durability", Fact::Number((*left).into()))
                .with("delta", Fact::Number((*delta).into())),
        ],
        Deed::ConstructBeacon(levels) => one(
            Trigger::ConstructBeacon,
            "level",
            Fact::Number((*levels).into()),
        ),
        Deed::ContainerLoot(table) => one(
            Trigger::PlayerGeneratesContainerLoot,
            "loot_table",
            id(table),
        ),
        Deed::Crafted {
            recipe,
            ingredients,
        } => {
            let ingredients = ingredients.iter().map(|i| item(data, i)).collect();
            vec![
                event(Trigger::RecipeCrafted)
                    .with("recipe", id(recipe))
                    .with("ingredients", Fact::List(ingredients)),
            ]
        }
        Deed::Traded {
            villager,
            item: stack,
        } => {
            let villager = Fact::record([("type", id(villager))]);
            vec![
                event(Trigger::VillagerTrade)
                    .with("villager", villager)
                    .with("item", item(data, stack)),
            ]
        }
        Deed::ShearedEquipment(mob, stack) => {
            let mob = Fact::record([("type", id(mob))]);
            vec![
                event(Trigger::PlayerShearedEquipment)
                    .with("entity", mob)
                    .with("item", item(data, stack)),
            ]
        }
        Deed::Unlocked(recipe) => one(Trigger::RecipeUnlocked, "recipe", id(recipe)),
        _ => Vec::new(),
    }
}
