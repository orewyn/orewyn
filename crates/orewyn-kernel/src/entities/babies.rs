//! The sizes of baby mobs, as the `BABY_DIMENSIONS` of version 26.4.1.
//!
//! `ponytail:` held in the source, as the sizes of the grown ones are; let
//! `cargo xtask extract-data` write both as a report.

/// Name, width, height and eye height of each type whose baby is not half of the grown one,
/// in the order of the names.
const BABIES: &[(&str, f32, f32, f32)] = &[
    ("armadillo", 0.42, 0.39, 0.218_75),
    ("axolotl", 0.375, 0.21, 0.093_75),
    ("camel", 0.95, 1.4, 1.38),
    ("camel_husk", 0.95, 1.4, 1.38),
    ("cat", 0.3, 0.35, 0.343_75),
    ("chicken", 0.3, 0.4, 0.281_25),
    ("cow", 0.45, 0.7, 0.69),
    ("dolphin", 0.585, 0.39, 0.093_75),
    ("drowned", 0.49, 0.98, 0.775),
    ("fox", 0.36, 0.42, 0.343_75),
    ("frostbite", 0.3, 0.975, 0.87),
    ("glow_squid", 0.5, 0.5, 0.37),
    ("goat", 0.45, 0.65, 0.593_75),
    ("happy_ghast", 0.95, 0.95, 0.468_75),
    ("hoglin", 0.75, 0.85, 0.625),
    ("horse", 0.977_538_8, 1.12, 1.064),
    ("husk", 0.49, 0.98, 0.825),
    ("mooshroom", 0.45, 0.7, 0.69),
    ("ocelot", 0.3, 0.35, 0.343_75),
    ("panda", 0.65, 0.625, 0.281_25),
    ("pig", 0.45, 0.45, 0.406_25),
    ("piglin", 0.49, 0.98, 0.78),
    ("polar_bear", 0.7, 0.7, 0.343_75),
    ("rabbit", 0.24, 0.4, 0.39),
    ("sheep", 0.45, 0.65, 0.656_25),
    ("skeleton_horse", 0.977_538_8, 1.12, 1.064),
    ("squid", 0.5, 0.5, 0.37),
    ("strider", 0.45, 0.85, 0.437_5),
    // A young sulfur cube is one of the smallest size.
    ("sulfur_cube", 0.49, 0.49, 0.175),
    ("turtle", 0.36, 0.12, 0.102),
    ("villager", 0.49, 0.98, 0.63),
    ("wolf", 0.3, 0.425, 0.343_75),
    ("zoglin", 0.75, 0.85, 0.625),
    ("zombie", 0.49, 0.98, 0.775),
    ("zombie_horse", 0.977_538_8, 1.12, 1.064),
    ("zombie_villager", 0.49, 0.98, 0.67),
    ("zombified_piglin", 0.49, 0.98, 0.78),
];

/// The height and eye height of a young camel that sits.
pub(super) const SITTING_CAMEL: (f32, f32) = (0.425, 0.41);

/// The width, height and eye height of the baby of `kind`, whose grown one has `adult`.
pub(super) fn baby_size(kind: &str, adult: (f32, f32, f32)) -> (f32, f32, f32) {
    match BABIES.binary_search_by_key(&kind, |row| row.0) {
        Ok(at) => BABIES
            .get(at)
            .map_or(adult, |&(_, width, height, eyes)| (width, height, eyes)),
        // Vanilla's `getAgeScale` of every other living entity.
        Err(_) => (adult.0 * 0.5, adult.1 * 0.5, adult.2 * 0.5),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_in_the_order_of_the_names() {
        assert!(BABIES.is_sorted_by_key(|row| row.0));
    }
}
