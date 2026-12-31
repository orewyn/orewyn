//! The rules of a mob's body: those of the plugin that runs the mobs of its world, else those
//! of vanilla 26.4.1.

use orewyn_shared::world::mobs::{
    Breeding, Brushing, GearSlot, Grazing, Laying, MobRules, NativeMobs, Shearing, Taming, Worn,
};

use crate::kernel::tick::State;

impl State {
    /// What runs the mobs of `world`.
    pub(super) fn mobs_of(&self, world: &str) -> Option<&dyn NativeMobs> {
        self.chunks.get(world)?.providers.mobs.as_deref()
    }

    /// The rules of the mobs of type `kind`, without `minecraft:`, in `world`.
    pub(super) fn mob_rules(&self, world: &str, kind: &str) -> MobRules {
        let mobs = self.mobs_of(world);
        mobs.and_then(|m| m.rules(kind))
            .unwrap_or_else(|| vanilla(kind, mobs.and_then(|m| m.tamed_by(kind))))
    }
}

/// The rules of vanilla. Only the mob that runs the type knows what tames it.
fn vanilla(kind: &str, tamed_by: Option<&str>) -> MobRules {
    let loot = matches!(kind, "sheep" | "mooshroom" | "snow_golem" | "bogged");
    let worn = match kind {
        "sulfur_cube" => Some((GearSlot::Body, None)),
        // The antenna of a copper golem is its saddle slot.
        "copper_golem" => Some((GearSlot::Saddle, Some("minecraft:poppy".to_owned()))),
        _ => None,
    };
    let lays = match kind {
        "chicken" => Some(("chicken_lay", "entity.chicken.egg")),
        "armadillo" => Some(("armadillo_shed", "entity.armadillo.scute_drop")),
        _ => None,
    };
    MobRules {
        breeding: Some(Breeding {
            love: 600,
            rest: 6_000,
            growth: 24_000,
            experience: [1, 7],
            item: None,
        }),
        taming: tamed_by.map(|item| Taming {
            items: vec![item.to_owned()],
            one_in: 3,
            trusts: false,
        }),
        wild_young: false,
        // No vanilla mob of the core is healed by food.
        healing: Vec::new(),
        tamed_food: false,
        shearing: (loot || worn.is_some()).then(|| Shearing {
            table: format!("minecraft:shearing/{kind}"),
            becomes: (kind == "mooshroom").then(|| "cow".to_owned()),
            worn: worn.map(|(slot, item)| Worn { slot, item }),
        }),
        brushing: (kind == "armadillo").then(|| Brushing {
            item: "minecraft:armadillo_scute".to_owned(),
            sound: "entity.armadillo.brush".to_owned(),
            wear: 16,
        }),
        grazing: Some(Grazing {
            plants: true,
            turf: true,
            growth: 60,
            regrows: true,
        }),
        laying: lays.map(|(table, sound)| Laying {
            table: format!("minecraft:gameplay/{table}"),
            sound: sound.to_owned(),
        }),
        // No vanilla mob of the core is armoured by its owner.
        armor: None,
        // The vanilla mobs arm themselves.
        gear: Vec::new(),
    }
}
