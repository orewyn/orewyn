//! Attribute values of weapons and armour, copied from `Items`,
//! `ToolMaterial` and `ArmorMaterials`.

/// What a held weapon or tool adds to its holder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeaponStats {
    /// Added to attack damage.
    pub damage: f32,
    /// Added to attack speed (4 attacks per second without it).
    pub speed: f32,
    /// A sword, which sweeps.
    pub sword: bool,
    /// Seconds a shield is disabled for (axes).
    pub disable_blocking_seconds: f32,
    /// The durability that a hit costs it, `item_damage_per_attack` in vanilla.
    pub wear: u32,
}

/// The damage of a hit by someone whose type does `base` with bare hands and who holds
/// `item`. Enchantments are the caller's.
#[must_use]
pub fn armed_damage(base: f32, item: Option<&str>) -> f32 {
    base + item.and_then(weapon).map_or(0.0, |w| w.damage)
}

/// One armour piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArmorStats {
    /// Armour points.
    pub armor: u8,
    /// Armour toughness.
    pub toughness: f32,
    /// Knockback resistance.
    pub knockback_resistance: f32,
}

/// Attack damage and speed baselines.
type Baseline = (f32, f32);

/// Per tool material: name, damage bonus, then the baselines of the axe and
/// the hoe, which differ by material, and the attack speed of the spear.
const TOOLS: &[(&str, f32, Baseline, Baseline, f32)] = &[
    ("wooden", 0.0, (6.0, -3.2), (0.0, -3.0), -2.461_538),
    ("stone", 1.0, (7.0, -3.2), (-1.0, -2.0), -2.666_666_6),
    ("copper", 1.0, (7.0, -3.2), (-1.0, -2.0), -2.823_529_5),
    ("iron", 2.0, (6.0, -3.1), (-2.0, -1.0), -2.947_368_4),
    ("golden", 0.0, (6.0, -3.0), (0.0, -3.0), -2.947_368_4),
    ("diamond", 3.0, (5.0, -3.0), (-3.0, 0.0), -3.047_619),
    ("netherite", 4.0, (5.0, -3.0), (-4.0, 0.0), -3.130_434_8),
];

/// The weapon with this item ID. `None` for anything that attacks like a
/// bare hand.
// ponytail: a hand-kept table; read the item components once items carry them.
#[must_use]
pub fn weapon(id: &str) -> Option<WeaponStats> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let stats = |damage, speed| WeaponStats {
        damage,
        speed,
        sword: false,
        disable_blocking_seconds: 0.0,
        wear: 1,
    };
    match name {
        "trident" => return Some(stats(8.0, -2.9)),
        "mace" => return Some(stats(5.0, -3.4)),
        _ => {}
    }
    let (material, tool) = name.split_once('_')?;
    let &(_, bonus, axe, hoe, spear) = TOOLS.iter().find(|t| t.0 == material)?;
    let (baseline, speed) = match tool {
        "sword" => (3.0, -2.4),
        "shovel" => (1.5, -3.0),
        "pickaxe" => (1.0, -2.8),
        "axe" => axe,
        "hoe" => hoe,
        // A spear hits with its material alone.
        "spear" => (0.0, spear),
        _ => return None,
    };
    Some(WeaponStats {
        sword: tool == "sword",
        disable_blocking_seconds: if tool == "axe" { 5.0 } else { 0.0 },
        // A digging tool is not made to fight with.
        wear: if matches!(tool, "sword" | "spear") {
            1
        } else {
            2
        },
        ..stats(baseline + bonus, speed)
    })
}

/// Per armour material: points of helmet, chestplate, leggings and boots,
/// toughness, knockback resistance.
const ARMOR: &[(&str, [u8; 4], f32, f32)] = &[
    ("leather", [1, 3, 2, 1], 0.0, 0.0),
    ("copper", [2, 4, 3, 1], 0.0, 0.0),
    ("chainmail", [2, 5, 4, 1], 0.0, 0.0),
    ("iron", [2, 6, 5, 2], 0.0, 0.0),
    ("golden", [2, 5, 3, 1], 0.0, 0.0),
    ("diamond", [3, 8, 6, 3], 2.0, 0.0),
    ("netherite", [3, 8, 6, 3], 3.0, 0.1),
    ("turtle", [2, 6, 5, 2], 0.0, 0.0),
];

/// The armour piece with this item ID.
#[must_use]
pub fn armor(id: &str) -> Option<ArmorStats> {
    let name = id.strip_prefix("minecraft:").unwrap_or(id);
    let (material, piece) = name.split_once('_')?;
    let &(_, points, toughness, knockback_resistance) = ARMOR.iter().find(|a| a.0 == material)?;
    let slot = ["helmet", "chestplate", "leggings", "boots"]
        .iter()
        .position(|p| *p == piece)?;
    if material == "turtle" && slot != 0 {
        return None;
    }
    Some(ArmorStats {
        armor: *points.get(slot)?,
        toughness,
        knockback_resistance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_weapon_raises_the_damage_of_who_holds_it() {
        let held = |item| armed_damage(3.0, item).to_bits();
        assert_eq!(held(None), 3.0_f32.to_bits());
        assert_eq!(held(Some("minecraft:stick")), 3.0_f32.to_bits());
        assert_eq!(held(Some("minecraft:iron_sword")), 8.0_f32.to_bits());
    }
}
