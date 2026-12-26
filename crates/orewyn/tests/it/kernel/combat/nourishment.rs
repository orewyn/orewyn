//! Hunger, eating and healing go as they did in vanilla: the same health, food, saturation,
//! exhaustion and use of an item on every tick of every difficulty, bit for bit. Cases and
//! recordings are in `tests/vanilla/food`.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use orewyn::kernel::combat::{
    Difficulty, Effect, EffectAction, EffectInstance, Food, FoodData, Living, Travel, food,
    peaceful_regeneration,
};

use super::hurt;

const DIFFICULTIES: [(&str, Difficulty); 4] = [
    ("peaceful", Difficulty::Peaceful),
    ("easy", Difficulty::Easy),
    ("normal", Difficulty::Normal),
    ("hard", Difficulty::Hard),
];

fn read(path: &Path) -> Value {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap()
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a float written as the shortest decimal"
)]
fn float(v: &Value) -> f32 {
    v.as_f64().unwrap() as f32
}

fn number(v: &Value) -> u64 {
    v.as_u64().unwrap()
}

fn effect(id: &str) -> Effect {
    match id {
        "minecraft:hunger" => Effect::Hunger,
        other => panic!("unknown effect {other}"),
    }
}

/// One player of one run.
struct Player {
    living: Living,
    food: FoodData,
    /// The item in use and its ticks left.
    eating: Option<(&'static Food, u32)>,
}

impl Player {
    fn new(spec: &Value) -> Self {
        let mut data = FoodData {
            food: u32::try_from(number(&spec["food"])).unwrap(),
            saturation: float(&spec["saturation"]),
            ..FoodData::default()
        };
        if let Some(exhaustion) = spec.get("exhaustion") {
            data.exhaust(float(exhaustion));
        }
        Self {
            living: hurt(float(&spec["health"])),
            food: data,
            eating: None,
        }
    }

    /// What the packets of a tick do, as vanilla does.
    fn act(&mut self, action: &Value, tick: u64) {
        let at = number(&action["at"]);
        let until = action.get("until").map_or(at, number);
        let every = action.get("every").map_or(1, number);
        if tick < at || tick > until || !(tick - at).is_multiple_of(every) {
            return;
        }
        let travel = match action["do"].as_str().unwrap() {
            "eat" => return self.start_eating(action["item"].as_str().unwrap()),
            "effect" => {
                let amplifier = u8::try_from(number(&action["amplifier"])).unwrap();
                let ticks = i32::try_from(number(&action["ticks"])).unwrap();
                let id = action["effect"].as_str().unwrap();
                let new = EffectInstance::new(effect(id), amplifier, ticks);
                self.living.add_effect(new);
                return;
            }
            "jump" => return self.food.jump(action["sprinting"] == json!(true)),
            "walk" | "crouch" | "airborne" => return,
            "sprint" => Travel::Sprinting,
            "swim" => Travel::Swimming,
            "underwater" => Travel::Submerged,
            "wade" => Travel::Wading,
            other => panic!("unknown action {other}"),
        };
        let by = &action["by"];
        let by = [&by[0], &by[1], &by[2]].map(|v| v.as_f64().unwrap());
        self.food.travel(travel, by);
    }

    fn start_eating(&mut self, id: &str) {
        let item = food(id).unwrap_or_else(|| panic!("no food {id}"));
        if self.eating.is_none() && item.edible(&self.food, false) {
            self.eating = Some((item, item.ticks));
        }
    }

    /// One tick in vanilla's order: effects, the item in use, peaceful regeneration, food.
    fn tick(&mut self, tick: u64, difficulty: Difficulty, natural: bool) {
        let data = &mut self.food;
        let age = i32::try_from(tick).unwrap();
        self.living.tick_effects(age, &mut |living, action| {
            match action {
                EffectAction::Heal(amount) => living.heal(amount),
                // Magic damage of an unarmoured player: absorption, then health.
                EffectAction::Magic(amount) => damage(living, amount),
                EffectAction::Exhaust(amount) => data.exhaust(amount),
                other => panic!("no case has {other:?}"),
            }
        });
        if let Some((item, left)) = self.eating.take() {
            if left > 1 {
                self.eating = Some((item, left - 1));
            } else {
                // Every food of the cases gives its effects for certain.
                item.consume(&mut self.food, &mut self.living, 0.0);
            }
        }
        if difficulty == Difficulty::Peaceful {
            peaceful_regeneration(&mut self.food, &mut self.living, tick, natural);
        }
        if let Some(starve) = self.food.tick(&mut self.living, difficulty, natural) {
            damage(&mut self.living, starve.0);
        }
    }

    /// As a row of the recording without its tick.
    fn row(&self) -> (u32, u32, u32, u32, bool) {
        (
            self.living.health.to_bits(),
            self.food.food,
            self.food.saturation.to_bits(),
            self.food.exhaustion.to_bits(),
            self.eating.is_some(),
        )
    }
}

fn damage(living: &mut Living, amount: f32) {
    let absorbed = amount.min(living.absorption);
    living.absorption -= absorbed;
    living.health = (living.health - (amount - absorbed)).max(0.0);
}

/// The first tick of a run that differs from the recording.
fn differs(spec: &Value, difficulty: Difficulty, rows: &[Value]) -> Option<String> {
    let natural = spec["natural_regeneration"] != json!(false);
    let mut player = Player::new(spec);
    let mut rows = rows.iter().peekable();
    let mut want = None;
    let mut last = None;
    for tick in 1..=number(&spec["ticks"]) {
        if player.living.is_dead() {
            break;
        }
        for action in spec["actions"].as_array().unwrap() {
            player.act(action, tick);
        }
        player.tick(tick, difficulty, natural);
        let got = player.row();
        let recorded = rows.next_if(|r| number(&r[0]) == tick);
        if let Some(r) = recorded {
            want = Some((
                float(&r[1]).to_bits(),
                u32::try_from(number(&r[2])).unwrap(),
                float(&r[3]).to_bits(),
                float(&r[4]).to_bits(),
                r[5].as_bool().unwrap(),
            ));
        }
        // A recording has a row where something changes, and only there.
        if want != Some(got) || recorded.is_some() != (last != Some(got)) {
            let seen = (player.living.health, player.food, player.eating.is_some());
            return Some(format!("tick {tick}: {seen:?}, vanilla {recorded:?}"));
        }
        last = Some(got);
    }
    rows.next()
        .map(|r| format!("the run ends before vanilla's row {r}"))
}

#[test]
fn every_difficulty_starves_feeds_and_heals_as_vanilla_did() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/vanilla/food");
    let mut names: Vec<_> = fs::read_dir(dir.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().file_name())
        .collect();
    names.sort();
    assert!(!names.is_empty());
    let mut wrong = Vec::new();
    for name in names {
        let file = name.to_string_lossy();
        let cases = read(&dir.join("cases").join(&name));
        let recording = read(&dir.join("recordings").join(&name));
        let cases = cases["cases"].as_array().unwrap();
        let seen = recording["cases"].as_array().unwrap();
        assert_eq!(
            cases.len(),
            seen.len(),
            "{file}: does not match its recording"
        );
        for (case, seen) in cases.iter().zip(seen) {
            assert_eq!(case, &seen["spec"], "{file}: does not match its recording");
            for (key, difficulty) in DIFFICULTIES {
                let rows = seen["runs"][key].as_array().unwrap();
                if let Some(why) = differs(case, difficulty, rows) {
                    wrong.push(format!("{file}, {}, {key}: {why}", case["name"]));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
