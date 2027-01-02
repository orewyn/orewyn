//! The size of each living entity that is no player, of version 26.4.1, for each entity type that
//! has default attributes.
//!
//! `ponytail:` adults of the smallest size only (babies are in `babies.rs`), held in the source, so a version change means
//! updating them; let `cargo xtask extract-data` write them as a report.

use std::sync::LazyLock;

use crate::kernel::entities::{Entity, babies, camel};
use crate::kernel::entity_tracking::EntityKind;
use crate::model::MetadataValue;

/// Name, width, height and eye height, in the order of the names.
const LIVING: &[(&str, f32, f32, f32)] = &[
    ("allay", 0.35, 0.6, 0.36),
    ("armadillo", 0.7, 0.65, 0.26),
    ("armor_stand", 0.5, 1.975, 1.777_5),
    ("axolotl", 0.75, 0.42, 0.275_1),
    ("bat", 0.5, 0.9, 0.45),
    ("bee", 0.55, 0.5, 0.3),
    ("blaze", 0.6, 1.8, 1.53),
    ("bogged", 0.6, 1.99, 1.74),
    ("breeze", 0.6, 1.77, 1.345_2),
    ("camel", 1.7, 2.375, 2.275),
    ("camel_husk", 1.7, 2.375, 2.275),
    ("cat", 0.6, 0.7, 0.35),
    ("cave_spider", 0.7, 0.5, 0.45),
    ("chicken", 0.4, 0.7, 0.644),
    ("cod", 0.5, 0.3, 0.195),
    ("copper_golem", 0.49, 0.98, 0.812_5),
    ("cow", 0.9, 1.4, 1.3),
    ("creaking", 0.9, 2.7, 2.3),
    ("creeper", 0.6, 1.7, 1.445),
    ("dolphin", 0.9, 0.6, 0.3),
    ("donkey", 1.396_484, 1.5, 1.425),
    ("drowned", 0.6, 1.95, 1.74),
    ("elder_guardian", 1.997_5, 1.997_5, 0.998_75),
    ("ender_dragon", 16.0, 8.0, 6.8),
    ("enderman", 0.6, 2.9, 2.55),
    ("endermite", 0.4, 0.3, 0.13),
    ("evoker", 0.6, 1.95, 1.657_5),
    ("fox", 0.6, 0.7, 0.4),
    ("frog", 0.5, 0.5, 0.425),
    ("frostbite", 0.6, 1.95, 1.74),
    ("ghast", 4.0, 4.0, 2.6),
    ("giant", 3.6, 12.0, 10.44),
    ("glow_squid", 0.8, 0.8, 0.4),
    ("goat", 0.9, 1.3, 1.105),
    ("guardian", 0.85, 0.85, 0.425),
    ("happy_ghast", 4.0, 4.0, 2.6),
    ("hoglin", 1.396_484, 1.4, 1.19),
    ("horse", 1.396_484, 1.6, 1.52),
    ("husk", 0.6, 1.95, 1.74),
    ("illusioner", 0.6, 1.95, 1.657_5),
    ("iron_golem", 1.4, 2.7, 2.295),
    ("llama", 0.9, 1.87, 1.776_5),
    ("magma_cube", 0.52, 0.52, 0.325),
    ("mannequin", 0.6, 1.8, 1.62),
    ("mooshroom", 0.9, 1.4, 1.3),
    ("mule", 1.396_484, 1.6, 1.52),
    ("nautilus", 0.875, 0.95, 0.275_1),
    ("ocelot", 0.6, 0.7, 0.595),
    ("panda", 1.3, 1.25, 1.062_5),
    ("parched", 0.6, 1.99, 1.74),
    ("parrot", 0.5, 0.9, 0.54),
    ("phantom", 0.9, 0.5, 0.175),
    ("pig", 0.9, 0.9, 0.765),
    ("piglin", 0.6, 1.95, 1.79),
    ("piglin_brute", 0.6, 1.95, 1.79),
    ("pillager", 0.6, 1.95, 1.657_5),
    ("polar_bear", 1.4, 1.4, 1.19),
    ("pufferfish", 0.35, 0.35, 0.227_5),
    ("rabbit", 0.49, 0.6, 0.59),
    ("ravager", 1.95, 2.2, 1.87),
    ("salmon", 0.7, 0.4, 0.26),
    ("sheep", 0.9, 1.3, 1.235),
    ("shulker", 1.0, 1.0, 0.5),
    ("silverfish", 0.4, 0.3, 0.13),
    ("skeleton", 0.6, 1.99, 1.74),
    ("skeleton_horse", 1.396_484, 1.6, 1.52),
    ("slime", 0.52, 0.52, 0.325),
    ("sniffer", 1.9, 1.75, 1.05),
    ("snow_golem", 0.7, 1.9, 1.7),
    ("spider", 1.4, 0.9, 0.65),
    ("squid", 0.8, 0.8, 0.4),
    ("stray", 0.6, 1.99, 1.74),
    ("strider", 0.9, 1.7, 1.445),
    ("sulfur_cube", 0.49, 0.49, 0.175),
    ("tadpole", 0.4, 0.3, 0.195),
    ("trader_llama", 0.9, 1.87, 1.776_5),
    ("tropical_fish", 0.5, 0.4, 0.26),
    ("turtle", 1.2, 0.4, 0.34),
    ("vex", 0.4, 0.8, 0.518_75),
    ("villager", 0.6, 1.95, 1.62),
    ("vindicator", 0.6, 1.95, 1.657_5),
    ("wandering_trader", 0.6, 1.95, 1.62),
    ("warden", 0.9, 2.9, 2.465),
    ("witch", 0.6, 1.95, 1.62),
    ("wither", 0.9, 3.5, 2.975),
    ("wither_skeleton", 0.7, 2.4, 2.1),
    ("wolf", 0.6, 0.85, 0.68),
    ("zoglin", 1.396_484, 1.4, 1.19),
    ("zombie", 0.6, 1.95, 1.74),
    ("zombie_horse", 1.396_484, 1.6, 1.52),
    ("zombie_nautilus", 0.875, 0.95, 0.275_1),
    ("zombie_villager", 0.6, 1.95, 1.74),
    ("zombified_piglin", 0.6, 1.95, 1.79),
];

/// The width, height and eye height of a living entity; `None` for an entity that lives
/// not, such as an item, and for a player, whose size follows its pose.
#[must_use]
pub fn living_size(name: &str) -> Option<(f32, f32, f32)> {
    let at = LIVING.binary_search_by_key(&name, |row| row.0).ok()?;
    LIVING
        .get(at)
        .map(|&(_, width, height, eyes)| (width, height, eyes))
}

/// [`living_size`] of each kind, by its number. It searches by name, and each change of an
/// entity and each tick asks for it.
static BY_KIND: LazyLock<Vec<Option<(f32, f32, f32)>>> = LazyLock::new(|| {
    EntityKind::all()
        .map(|(_, k)| living_size(k.name))
        .collect()
});

/// [`living_size`] of the entity type `kind`, without a search.
pub(crate) fn body_of(kind: EntityKind) -> Option<(f32, f32, f32)> {
    BY_KIND.get(usize::from(kind.0)).copied().flatten()
}

impl Entity {
    /// The width, height and eye height of a living entity that is no player, as it is now:
    /// young, sitting, or as big as its cube or puff makes it. A mannequin's pose is not in it.
    pub(crate) fn size_now(&self) -> Option<(f32, f32, f32)> {
        let adult = body_of(self.kind)?;
        let (width, height, eyes) = match self.kind.info() {
            Some(kind) if self.life.is_baby() => babies::baby_size(kind.name, adult),
            _ => adult,
        };
        let (height, eyes) = camel::sitting_size(self).unwrap_or((height, eyes));
        let scale = self.scale();
        Some((width * scale, height * scale, eyes * scale))
    }
}

/// How high above its feet the eyes of a living entity that is no player are, as it is now;
/// `None` for an entity that lives not and for a player.
pub(crate) fn living_eyes(entity: &Entity) -> Option<f32> {
    entity.size_now().map(|(.., eyes)| eyes)
}

/// How high above its feet the eyes of an entity that is no player are, as the `eyeHeight` of
/// version 26.4.1: its own for a few types, else 0.85 of its height. `None` for one whose size
/// is not listed.
pub(crate) fn eye_height(entity: &Entity) -> Option<f32> {
    let kind = entity.kind.info()?.name;
    if let Some(eyes) = living_eyes(entity) {
        return Some(eyes);
    }
    Some(match kind {
        "arrow" | "spectral_arrow" | "trident" => 0.13,
        "tnt" => 0.15,
        "item" => 0.2125,
        "item_frame" | "glow_item_frame" | "wind_charge" | "breeze_wind_charge" => 0.0,
        "leash_knot" => 0.0625,
        k if k.ends_with("_boat") || k.ends_with("_raft") => 0.5625,
        #[expect(clippy::cast_possible_truncation, reason = "the size of an entity")]
        _ => target_size(kind, entity)?.1 as f32 * 0.85,
    })
}

/// The width and height that a ray hits of an entity that is no player; `None` for one that
/// nothing can point at, such as a display.
///
/// `ponytail:` hanging entities are not listed. Upgrade path: with the report of the sizes.
pub(crate) fn target_size(kind: &str, entity: &Entity) -> Option<(f64, f64)> {
    if living_size(kind).is_some() {
        let (width, height) = entity.posed_size()?;
        return Some((f64::from(width), f64::from(height)));
    }
    if let Some(loose) = &entity.loose {
        let side = crate::kernel::drops::size_of(loose);
        return Some((side, side));
    }
    if kind == "interaction" {
        let value = |index| match entity.metadata.iter().find(|(i, _)| *i == index) {
            Some((_, MetadataValue::Float(v))) => f64::from(*v),
            _ => 1.0,
        };
        return Some((value(8), value(9)));
    }
    kind_size(kind)
}

/// The width and height that a ray hits of a grown entity of `kind` that is no player and
/// has no state that changes them. An interaction entity and a loose one have one.
pub(crate) fn kind_size(kind: &str) -> Option<(f64, f64)> {
    if let Some((width, height, _)) = living_size(kind) {
        return Some((f64::from(width), f64::from(height)));
    }
    let size = match kind {
        "end_crystal" => (2.0, 2.0),
        "tnt" | "falling_block" => (0.98, 0.98),
        "fireball" | "dragon_fireball" => (1.0, 1.0),
        "arrow" | "spectral_arrow" | "trident" => (0.5, 0.5),
        "small_fireball" | "shulker_bullet" | "wind_charge" | "breeze_wind_charge"
        | "wither_skull" => (0.3125, 0.3125),
        "snowball" | "ice_ball" | "egg" | "ender_pearl" | "experience_bottle" | "llama_spit" => {
            (0.25, 0.25)
        }
        k if k.ends_with("minecart") => (0.98, 0.7),
        k if k.ends_with("_boat") || k.ends_with("_raft") => (1.375, 0.5625),
        _ => return None,
    };
    Some(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_in_the_order_of_the_names() {
        assert!(LIVING.is_sorted_by_key(|row| row.0));
    }
}
