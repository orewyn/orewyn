//! The egg that a mob lays: what `gameplay/chicken_lay` gives for its variant.

use orewyn_shared::world::game_rules::MOB_DROPS;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MetadataValue, SoundCategory};

impl State {
    /// Drops an egg of the colour of the climate of `id`, with the sound of laying.
    pub(super) fn lay_egg(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (world, at) = (e.world().clone(), e.position);
        if e.kind.info().is_some_and(|k| k.name == "armadillo") {
            return self.shed_scute(&world, at);
        }
        let variant = e.metadata.iter().find_map(|(_, value)| match value {
            MetadataValue::Variant(_, name) => Some(&**name),
            _ => None,
        });
        let egg = egg_of(variant);
        if !self.rules_of(&world).bool(MOB_DROPS) {
            return;
        }
        let data = &self.inventories.data;
        let format = data.format.as_ref();
        let Some(stack) = format.and_then(|f| f.loot_stack(&data.table, egg, 1, "")) else {
            return;
        };
        self.made_flow(&stack, crate::kernel::item_flow::Cause::Loot);
        self.drop_from_entity(&world, at, stack);
        let neutral = SoundCategory::Neutral;
        self.sound_near(&world, at, "entity.chicken.egg", neutral, (1.0, 1.0));
    }
}

/// The egg of a chicken of `variant`, which is temperate without one.
fn egg_of(variant: Option<&str>) -> &'static str {
    match variant {
        Some("warm") => "minecraft:brown_egg",
        Some("cold") => "minecraft:blue_egg",
        _ => "minecraft:egg",
    }
}

#[cfg(test)]
mod tests {
    use super::egg_of;

    #[test]
    fn a_hen_lays_the_egg_of_its_climate() {
        assert_eq!(egg_of(None), "minecraft:egg");
        assert_eq!(egg_of(Some("temperate")), "minecraft:egg");
        assert_eq!(egg_of(Some("warm")), "minecraft:brown_egg");
        assert_eq!(egg_of(Some("cold")), "minecraft:blue_egg");
    }
}
