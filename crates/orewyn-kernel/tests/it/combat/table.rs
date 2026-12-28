//! The table of hits: weapon, armour and effect give the vanilla damage.

use orewyn_kernel::combat::harness::{Blow, Case, check};
use orewyn_kernel::combat::{Difficulty, Effect, Enchant, Enchantment, Traits, weapon};

use super::{close, data};
use crate::combat_data::vanilla_data;

const fn level(kind: Enchant, level: u8) -> Enchantment {
    Enchantment { kind, level }
}

const DIAMOND: &[&str] = &[
    "diamond_helmet",
    "diamond_chestplate",
    "diamond_leggings",
    "diamond_boots",
];
const PROT_IV: &[Enchantment] = &[level(Enchant::Protection, 4); 4];
const SHARP_V: &[Enchantment] = &[level(Enchant::Sharpness, 5)];
const SMITE_V: &[Enchantment] = &[level(Enchant::Smite, 5)];

const BREACH_IV: &[Enchantment] = &[level(Enchant::Breach, 4)];
const FIRE_IV: &[Enchantment] = &[level(Enchant::FireProtection, 4)];
const BLAST_IV: &[Enchantment] = &[level(Enchant::BlastProtection, 4)];
const FEATHER_IV: &[Enchantment] = &[level(Enchant::FeatherFalling, 4)];
const PROT_X: &[Enchantment] = &[level(Enchant::Protection, 10); 4];

/// Name, row, health lost.
type Row = (&'static str, Case<'static>, f32);

#[rustfmt::skip]
fn weapons() -> Vec<Row> {
    let base = Case::default();
    let sword = Case { weapon: Some("diamond_sword"), ..base };
    let undead = Traits { sensitive_to_smite: true, ..Traits::default() };
    vec![
        ("bare hand", base, 1.0),
        ("diamond sword", sword, 7.0),
        ("netherite axe", Case { weapon: Some("netherite_axe"), ..base }, 10.0),
        ("iron pickaxe", Case { weapon: Some("iron_pickaxe"), ..base }, 4.0),
        ("trident", Case { weapon: Some("trident"), ..base }, 9.0),
        ("critical", Case { falling: true, ..sword }, 10.5),
        ("sprinting cannot crit", Case { falling: true, sprinting: true, ..sword }, 7.0),
        ("no cooldown", Case { ticks_since_attack: 0, ..sword }, 7.0 * (0.2 + 0.04 * 0.04 * 0.8)),
        ("sharpness V", Case { weapon_enchantments: SHARP_V, ..sword }, 10.0),
        ("sharpness is not critical", Case { weapon_enchantments: SHARP_V, falling: true, ..sword }, 13.5),
        ("smite V", Case { weapon_enchantments: SMITE_V, target: undead, ..sword }, 19.5),
        ("smite on the living", Case { weapon_enchantments: SMITE_V, ..sword }, 7.0),
        ("strength II", Case { attacker_effects: &[(Effect::Strength, 1)], ..sword }, 13.0),
        ("weakness", Case { attacker_effects: &[(Effect::Weakness, 0)], ..sword }, 3.0),
    ]
}

#[rustfmt::skip]
fn reductions() -> Vec<Row> {
    let base = Case::default();
    let sword = Case { weapon: Some("diamond_sword"), ..base };
    let lava = Case { blow: Blow::Raw("lava", 10.0), armor: DIAMOND, ..base };
    vec![
        // 20 armour, toughness 8: 20 - 7 / 4 = 18.25, so 7 * (1 - 0.73)
        ("diamond armour", Case { armor: DIAMOND, ..sword }, 1.89),
        // 1.89 * (1 - 16/25)
        ("protection IV", Case { armor: DIAMOND, armor_enchantments: PROT_IV, ..sword }, 0.6804),
        // fraction 0.73 - 0.15 * 4
        ("breach IV", Case { armor: DIAMOND, weapon_enchantments: BREACH_IV, ..sword }, 6.09),
        ("resistance II", Case { target_effects: &[(Effect::Resistance, 1)], ..sword }, 4.2),
        ("resistance V", Case { target_effects: &[(Effect::Resistance, 4)], ..sword }, 0.0),
        // 20 - 10 / 4 = 17.5, so 10 * 0.3
        ("lava on diamond", lava, 3.0),
        ("fire protection IV", Case { armor_enchantments: FIRE_IV, ..lava }, 2.04),
        ("blast protection, no blast", Case { armor_enchantments: BLAST_IV, ..lava }, 3.0),
        ("feather falling IV", Case { blow: Blow::Raw("fall", 7.0), armor: DIAMOND, armor_enchantments: FEATHER_IV, ..base }, 3.64),
        ("protection caps at 20", Case { blow: Blow::Raw("magic", 10.0), armor_enchantments: PROT_X, ..base }, 2.0),
        ("anvil on helmet", Case { blow: Blow::Raw("falling_anvil", 8.0), armor: &["leather_helmet"], ..base }, 8.0 * 0.75 * (1.0 - 0.2 / 25.0)),
        // starving ignores resistance and protection
        ("starve", Case { blow: Blow::Raw("starve", 1.0), target_effects: &[(Effect::Resistance, 4)], armor_enchantments: PROT_IV, ..base }, 1.0),
    ]
}

#[rustfmt::skip]
fn difficulties() -> Vec<Row> {
    let base = Case::default();
    let zombie = Case { mob_damage: Some(3.0), ..base };
    let freezing = Traits { player: false, freeze_hurts_extra: true, ..Traits::default() };
    vec![
        ("mob on easy", Case { difficulty: Difficulty::Easy, ..zombie }, 2.5),
        ("mob on normal", zombie, 3.0),
        ("mob on hard", Case { difficulty: Difficulty::Hard, ..zombie }, 4.5),
        ("player on hard", Case { difficulty: Difficulty::Hard, ..base }, 1.0),
        ("explosion on hard", Case { blow: Blow::Raw("explosion", 10.0), difficulty: Difficulty::Hard, ..base }, 15.0),
        ("frozen blaze", Case { blow: Blow::Raw("freeze", 1.0), target: freezing, ..base }, 5.0),
    ]
}

#[test]
fn hits_deal_the_vanilla_damage() {
    let rows = [weapons(), reductions(), difficulties()].concat();
    assert_eq!(check(data(), &rows), Vec::<String>::new());
}

#[test]
fn the_harness_reports_a_row_that_differs() {
    let rows = [("bare hand", Case::default(), 2.0)];
    assert_eq!(check(data(), &rows), ["bare hand: 1 != 2"]);
}

#[test]
fn some_hits_do_not_happen() {
    let base = Case::default();
    let creative = Traits {
        player: true,
        invulnerable: true,
        ..Traits::default()
    };
    let rows: &[(&str, Case<'_>)] = &[
        (
            "mob on peaceful",
            Case {
                mob_damage: Some(3.0),
                difficulty: Difficulty::Peaceful,
                ..base
            },
        ),
        (
            "creative",
            Case {
                target: creative,
                ..base
            },
        ),
        (
            "fire resistance",
            Case {
                blow: Blow::Raw("lava", 4.0),
                target_effects: &[(Effect::FireResistance, 0)],
                ..base
            },
        ),
    ];
    for (name, case) in rows {
        assert_eq!(case.run(data()).unwrap(), None, "{name}");
    }
    let void = Case {
        blow: Blow::Raw("out_of_world", 4.0),
        target: creative,
        ..base
    };
    close(
        void.run(data()).unwrap().expect("void").resolved.health,
        4.0,
    );
}

#[test]
fn unknown_rows_are_errors() {
    let case = Case {
        weapon: Some("stick_of_doom"),
        ..Case::default()
    };
    assert!(case.run(data()).is_err());
}

/// Every item with a `weapon` component, as vanilla reports it, costs what we say it does.
#[test]
fn a_hit_costs_a_weapon_what_vanilla_says() {
    let items = vanilla_data().join("reports/items");
    let mut seen = 0;
    for entry in std::fs::read_dir(items).expect("item reports") {
        let path = entry.expect("entry").path();
        let text = std::fs::read(&path).expect("item report");
        let item: serde_json::Value = serde_json::from_slice(&text).expect("json");
        let Some(component) = item["components"].get("minecraft:weapon") else {
            continue;
        };
        let name = path.file_stem().and_then(|n| n.to_str()).expect("name");
        let vanilla = component["item_damage_per_attack"].as_u64().unwrap_or(1);
        let ours = weapon(name).map(|w| u64::from(w.wear));
        assert_eq!(ours, Some(vanilla), "{name}");
        seen += 1;
    }
    assert!(seen > 40, "{seen}");
}
