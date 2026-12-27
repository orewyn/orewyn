//! What an entity type makes of an effect, as vanilla's entity tags do.

use crate::model::Effect;

/// The entity types in `#undead`, without `minecraft:`.
const UNDEAD: [&str; 16] = [
    "bogged",
    "camel_husk",
    "drowned",
    "husk",
    "parched",
    "phantom",
    "skeleton",
    "skeleton_horse",
    "stray",
    "wither",
    "wither_skeleton",
    "zoglin",
    "zombie",
    "zombie_horse",
    "zombie_nautilus",
    "zombie_villager",
];

/// Whether healing hurts a mob of this type and harming heals it.
pub(crate) fn undead(kind: &str) -> bool {
    kind == "zombified_piglin" || UNDEAD.contains(&kind)
}

/// Whether a mob of this type takes this effect, as vanilla does.
pub(super) fn affects(kind: &str, effect: Effect) -> bool {
    let spider = matches!(kind, "spider" | "cave_spider");
    match effect {
        Effect::Regeneration => !undead(kind),
        Effect::Poison => !undead(kind) && !spider,
        Effect::Wither => !matches!(kind, "wither" | "wither_skeleton"),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_undead_take_no_poison_or_regeneration() {
        assert!(undead("zombie") && undead("zombified_piglin") && !undead("cow"));
        assert!(!affects("skeleton", Effect::Poison));
        assert!(!affects("zombie", Effect::Regeneration));
        assert!(affects("zombie", Effect::Slowness) && affects("cow", Effect::Poison));
    }
}
