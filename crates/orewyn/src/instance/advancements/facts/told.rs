//! The facts of what only a plugin knows of.

use orewyn_shared::world::BiomeRegistry;

use super::entity::described;
use super::stack::held;
use super::strikes::own_blow;
use super::{block, id, item};
use crate::model::item::ItemData;
use crate::model::{Deed, Doer, ToldDeed};
use crate::vanilla::progress::{Fact, Trigger, TriggerEvent};

/// The events of a deed that a plugin told of.
pub(super) fn events(
    biomes: &BiomeRegistry,
    items: &ItemData,
    event: &impl Fn(Trigger) -> TriggerEvent,
    doer: &Doer,
    deed: &Deed,
) -> Vec<TriggerEvent> {
    let Deed::Told(told) = deed else {
        return Vec::new();
    };
    let entity = |about| described(biomes, items, doer, about);
    vec![match told {
        ToldDeed::HeroOfTheVillage => event(Trigger::HeroOfTheVillage),
        ToldDeed::VoluntaryExile => event(Trigger::VoluntaryExile),
        ToldDeed::CuredZombieVillager { zombie, villager } => event(Trigger::CuredZombieVillager)
            .with("zombie", entity(zombie))
            .with("villager", entity(villager)),
        ToldDeed::BeeNestDestroyed {
            block: nest,
            tool,
            bees,
        } => event(Trigger::BeeNestDestroyed)
            .with("block", block(nest))
            .with("item", held(items, tool.as_ref()))
            .with("num_bees_inside", Fact::Number((*bees).into())),
        ToldDeed::KillNearSculkCatalyst { victim, blow } => {
            event(Trigger::KillMobNearSculkCatalyst)
                .with("entity", entity(victim))
                .with("killing_blow", own_blow(items, doer, blow))
        }
        ToldDeed::CrafterCrafted {
            recipe,
            ingredients,
        } => event(Trigger::CrafterRecipeCrafted)
            .with("recipe", id(recipe))
            .with(
                "ingredients",
                Fact::List(ingredients.iter().map(|i| item(items, i)).collect()),
            ),
    }]
}
