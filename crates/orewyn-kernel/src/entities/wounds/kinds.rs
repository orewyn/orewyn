//! What an entity type makes of an effect, as vanilla's entity tags say.

use crate::kernel::combat::Traits;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Effect;

/// The living types that vanilla 26.4.1 builds with `fireImmune()`: nothing that burns hurts
/// one. A property of the type there, not a tag.
///
/// `ponytail:` a table in the source, so a version change means reading `EntityTypes` again.
/// Upgrade path: `cargo xtask extract-data` writes it as a report.
const FIRE_IMMUNE_TYPES: [&str; 12] = [
    "blaze",
    "ender_dragon",
    "ghast",
    "magma_cube",
    "shulker",
    "strider",
    "vex",
    "warden",
    "wither",
    "wither_skeleton",
    "zoglin",
    "zombified_piglin",
];

/// Whether the entity type `kind`, without `minecraft:`, is fire immune.
pub(super) fn fire_immune(kind: &str) -> bool {
    FIRE_IMMUNE_TYPES.contains(&kind.strip_prefix("minecraft:").unwrap_or(kind))
}

/// The tag of the entity types that do not take `effect`.
const fn immunity(effect: Effect) -> Option<&'static str> {
    match effect {
        Effect::Regeneration => Some("minecraft:immune_to_regeneration"),
        Effect::Poison => Some("minecraft:immune_to_poison"),
        Effect::Wither => Some("minecraft:immune_to_wither"),
        Effect::Weakness => Some("minecraft:immune_to_weakness"),
        Effect::Infested => Some("minecraft:immune_to_infested"),
        Effect::Oozing => Some("minecraft:immune_to_oozing"),
        _ => None,
    }
}

impl State {
    /// Whether the entity type `kind`, without `minecraft:`, is in a tag, as the world's
    /// packs leave it.
    pub(crate) fn kind_in(&self, kind: &str) -> impl Fn(&str) -> bool {
        let id = format!("minecraft:{kind}");
        move |tag| {
            let members = self.commands.entity_tags.get(tag);
            members.is_some_and(|m| m.contains(&id))
        }
    }

    /// Whether a mob never drowns where it is: its type is in the tag of those that breathe
    /// under water. A fish and a squid are in it and still suffocate out of water.
    pub(super) fn never_drowns(&self, id: EntityId, in_water: bool) -> bool {
        let Some(e) = self.entities.all.get(&id) else {
            return false;
        };
        let gasps = !in_water
            && e.living
                .as_ref()
                .is_some_and(|b| b.swim.is_some() || b.drifts);
        let tagged = |name| self.kind_in(name)("minecraft:can_breathe_under_water");
        !gasps && e.kind.info().is_some_and(|k| tagged(k.name))
    }

    /// Whether a mob of this type takes this effect, as vanilla does.
    pub(super) fn affects(&self, kind: &str, effect: Effect) -> bool {
        !immunity(effect).is_some_and(self.kind_in(kind))
    }

    /// What a hit on a mob of this type depends on. A provider may also call its own mob
    /// undead, which lets Smite reach it.
    pub(super) fn traits_of(&self, kind: &str, undead: bool) -> Traits {
        let is = self.kind_in(kind);
        Traits {
            // A property of the type in vanilla, not a tag.
            fire_immune: fire_immune(kind),
            fall_immune: is("minecraft:fall_damage_immune"),
            freeze_hurts_extra: is("minecraft:freeze_hurts_extra_types"),
            inverted_heal_and_harm: is("minecraft:inverted_healing_and_harm"),
            sensitive_to_smite: undead || is("minecraft:sensitive_to_smite"),
            sensitive_to_bane: is("minecraft:sensitive_to_bane_of_arthropods"),
            sensitive_to_impaling: is("minecraft:sensitive_to_impaling"),
            ..Traits::default()
        }
    }
}
