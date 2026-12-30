//! Thrown things fly and hit as in vanilla, tick by tick.

use orewyn::kernel::combat::{
    Effect, EffectAction, Living, Potion, Traits, splash_duration, splash_scale,
};
use orewyn::kernel::projectiles::{Flight, Hit};
use orewyn::model::item::PotionContents;
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::physics::{Aabb, BlockReader};
use serde_json::Value;

use orewyn::vanilla::physics::VanillaPhysics;

use crate::common::{flat, vanilla};

struct Area {
    /// The corners of each filled box, with its state.
    blocks: Vec<([i32; 3], [i32; 3], u32)>,
}

impl BlockReader for Area {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        let inside = |(from, to, _): &&([i32; 3], [i32; 3], u32)| {
            (0..3).all(|a| (from[a]..=to[a]).contains(&[x, y, z][a]))
        };
        Some(self.blocks.iter().rev().find(inside).map_or(0, |b| b.2))
    }
}

fn floats(value: &Value) -> Vec<f64> {
    let values = value.as_array().expect("a list of numbers");
    values
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

fn three(value: &Value) -> [f64; 3] {
    floats(value).try_into().expect("three numbers")
}

fn read(kind: &str, name: &str) -> Value {
    let path = format!(
        "{}/tests/vanilla/projectiles/{kind}/{name}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("JSON")
}

/// The filled boxes of a case.
fn area(case: &Value, registry: &BlockRegistry) -> Area {
    let blocks = case["blocks"].as_array().expect("blocks").iter();
    Area {
        blocks: blocks
            .map(|b| {
                let corner = |key: &str| {
                    let values = serde_json::from_value(b[key].clone());
                    values.expect("three whole numbers")
                };
                let name = b["state"].as_str().expect("a state");
                let state = registry.state_id_or_default(name, &[]).expect("a state");
                (corner("from"), corner("to"), state)
            })
            .collect(),
    }
}

/// The flight of one throw, at its start.
fn thrown(throw: &Value) -> Flight {
    let (position, velocity) = (three(&throw["position"]), three(&throw["velocity"]));
    match throw["kind"].as_str() {
        Some("wind_charge") => Flight::wind(position, velocity),
        Some("small_fireball") => Flight::fireball(position, velocity),
        Some("firework_rocket") => {
            let angled = throw["angled"].as_bool().unwrap_or(false);
            Flight::rocket(position, velocity, angled)
        }
        Some("arrow") => Flight::arrow(position, velocity),
        Some("trident") => Flight::trident(position, velocity),
        Some("splash_potion" | "lingering_potion") => Flight::potion(position, velocity),
        Some("experience_bottle") => Flight::bottle(position, velocity),
        _ => Flight::thrown(position, velocity),
    }
}

/// Flies one throw and compares each tick with what vanilla recorded.
fn follow(
    name: &str,
    throw: &Value,
    flight: &Value,
    area: &Area,
    physics: &VanillaPhysics,
    targets: &[Aabb],
) {
    let arrow = throw["kind"] == "arrow" || throw["kind"] == "trident";
    let rocket = throw["kind"] == "firework_rocket";
    let starred = throw["stars"].as_u64().is_some_and(|n| n > 0);
    let mut ours = thrown(throw);
    let ticks = flight.as_array().expect("ticks");
    let trident = throw["kind"] == "trident";
    // A trident hits one entity, then nothing.
    let mut spent = false;
    for (tick, at) in ticks.iter().enumerate() {
        let in_the_way = if spent { &[][..] } else { targets };
        let hit: Option<Hit> = ours.advance(area, physics, in_the_way);
        let bounced = trident && matches!(hit, Some(Hit::Entity(_)));
        spent |= bounced;
        let at = floats(at);
        // An arrow or a trident stays in a block and a rocket without stars flies on;
        // all else that hits is gone.
        let stays = arrow || (rocket && !starred);
        let gone = !bounced && hit.is_some_and(|h| !(stays && matches!(h, Hit::Block(_))));
        let mut seen = ours.position.to_vec();
        if !gone {
            seen.extend(ours.velocity);
        }
        assert_eq!(seen, at, "{name}, {throw}, tick {}", tick + 1);
        assert_eq!(gone, at.len() == 3, "{name}, {throw}, tick {}", tick + 1);
    }
}

#[test]
fn flights_match_vanilla_tick_for_tick() {
    let registry = flat::registry();
    let report = vanilla::dir().join("reports/collision.json");
    let report = std::fs::read_to_string(report).expect("run `cargo xtask extract-data`");
    let physics = VanillaPhysics::from_report(&report, &registry).expect("the collision report");
    for name in [
        "open_air",
        "blocks_and_water",
        "targets",
        "arrows",
        "tridents",
        "wind",
        "rockets",
        "burst",
        "fireballs",
    ] {
        let case = read("cases", name);
        let recording = read("recordings", name);
        let area = area(&case, &registry);
        // Armour stands.
        let targets: Vec<Aabb> = case["targets"]
            .as_array()
            .expect("targets")
            .iter()
            .map(|t| Aabb::of_entity(three(t).into(), f64::from(0.5_f32), f64::from(1.975_f32)))
            .collect();
        let throws = case["throws"].as_array().expect("throws");
        for (throw, flight) in throws
            .iter()
            .zip(recording["flights"].as_array().expect("flights"))
        {
            follow(name, throw, flight, &area, &physics, &targets);
        }
    }
}

/// Vanilla throws each potion at a pig; Orewyn's rules give the pig the same effects.
#[test]
fn splashes_give_what_vanilla_gives() {
    let (case, recording) = (read("cases", "splashes"), read("recordings", "splashes"));
    let shots = case["splashes"].as_array().expect("splashes");
    let results = recording["splashes"].as_array().expect("splashes");
    assert_eq!(shots.len(), results.len());
    for (shot, result) in shots.iter().zip(results) {
        let lingering = shot["item"] == "lingering_potion";
        let contents = PotionContents {
            potion: shot["potion"].as_str().map(str::to_owned),
            ..PotionContents::default()
        };
        let potion = Potion::of(contents, if lingering { 0.25 } else { 1.0 });
        let burst = Aabb::of_entity(three(&result["burst"]).into(), 0.25, 0.25);
        let pig = Aabb::of_entity(
            three(&shot["target"]).into(),
            f64::from(0.9_f32),
            f64::from(0.9_f32),
        );
        let flown = result["flown"].as_u64().expect("ticks");
        let flown = f32::from(u16::try_from(flown).expect("few"));
        let margin = f64::from(((flown - 2.0) / 20.0).clamp(0.0, 0.3));
        let scale = if lingering {
            Some(0.5)
        } else {
            splash_scale(&burst, &pig, margin)
        };
        let scale = scale.unwrap_or_else(|| panic!("{shot}: out of reach"));
        let mut given = Vec::new();
        let mut damage = 0.0;
        let living = Living::new(10.0, Traits::default());
        for effect in &potion.effects {
            if effect.effect.is_instant() {
                let action = living.instant_effect(effect.effect, effect.amplifier, Some(scale));
                if let Some(EffectAction::Magic(amount)) = action {
                    damage += amount;
                }
            } else if lingering {
                given.extend(
                    potion
                        .scaled_effects()
                        .iter()
                        .filter(|e| e.effect == effect.effect)
                        .map(|e| (e.effect, e.amplifier, e.duration)),
                );
            } else if let Some(ticks) =
                splash_duration(effect.duration, scale, potion.duration_scale)
            {
                given.push((effect.effect, effect.amplifier, ticks));
            }
        }
        given.sort_by_key(|g| format!("minecraft:{}", g.0.name()));
        let theirs: Vec<_> = result["effects"]
            .as_array()
            .expect("effects")
            .iter()
            .map(|e| {
                let effect = Effect::from_name(e["id"].as_str().expect("id")).expect("effect");
                let amplifier = u8::try_from(e["amplifier"].as_u64().expect("level"));
                let duration = i32::try_from(e["duration"].as_i64().expect("ticks"));
                (
                    effect,
                    amplifier.expect("a byte"),
                    duration.expect("an int"),
                )
            })
            .collect();
        assert_eq!(given, theirs, "{shot}");
        let dealt = result["damage"].as_f64().expect("damage");
        assert_eq!(f64::from(damage).to_bits(), dealt.to_bits(), "{shot}");
    }
}
