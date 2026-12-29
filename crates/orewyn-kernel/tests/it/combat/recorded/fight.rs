//! One fight of a case, played with the rules the way the oracle plays it in vanilla.

use serde_json::Value;

use orewyn_kernel::combat::{
    Aabb, AttackState, Cause, CombatData, Difficulty, Effect, EffectInstance, Enchant, Enchantment,
    Living, PendingHit, Source, Stance, Swing, Traits, WeaponStats, armor, in_sweep_range,
    sweep_damage, swing, weapon,
};

/// Where the oracle puts the attacker and the victim.
const ATTACKER: [f64; 3] = [0.5, -60.0, 0.5];
const VICTIM: [f64; 3] = [0.5, -60.0, 2.5];
/// Ticks since the last attack when a fight begins.
const RESTED: u32 = 100;

pub struct Bystander {
    pub body: Living,
    position: [f64; 3],
}

pub struct Fight {
    difficulty: Difficulty,
    attacker: Living,
    mob: bool,
    weapon: Option<WeaponStats>,
    enchantments: Vec<Enchantment>,
    since: u32,
    pub victim: Living,
    victim_box: Aabb,
    shield: Option<u32>,
    pub others: Vec<Bystander>,
}

/// The living entity of a type, with the width and height of its box.
fn entity(kind: &str) -> (Living, f64, f64) {
    let mut traits = Traits::default();
    let (health, armor, width, height) = match kind {
        "player" => {
            traits.player = true;
            (20.0, 0.0, 0.6, 1.8)
        }
        "zombie" => {
            traits.sensitive_to_smite = true;
            traits.inverted_heal_and_harm = true;
            (20.0, 2.0, 0.6, 1.95)
        }
        "spider" => {
            traits.sensitive_to_bane = true;
            (16.0, 0.0, 1.4, 0.9)
        }
        "pig" => (10.0, 0.0, 0.9, 0.9),
        other => panic!("unknown entity {other}"),
    };
    let mut living = Living::new(health, traits);
    living.equipment.armor = armor;
    (living, width, height)
}

fn body_box(at: [f64; 3], width: f64, height: f64) -> Aabb {
    let half = width / 2.0;
    Aabb {
        min: [at[0] - half, at[1], at[2] - half],
        max: [at[0] + half, at[1] + height, at[2] + half],
    }
}

fn enchantments(of: &Value) -> Vec<Enchantment> {
    let kind = |name: &str| match name {
        "protection" => Enchant::Protection,
        "fire_protection" => Enchant::FireProtection,
        "sharpness" => Enchant::Sharpness,
        "smite" => Enchant::Smite,
        "bane_of_arthropods" => Enchant::BaneOfArthropods,
        "sweeping_edge" => Enchant::SweepingEdge,
        "breach" => Enchant::Breach,
        other => panic!("unknown enchantment {other}"),
    };
    let levels = of["enchantments"].as_object().into_iter().flatten();
    levels
        .map(|(name, level)| Enchantment {
            kind: kind(name),
            level: u8::try_from(level.as_u64().unwrap()).unwrap(),
        })
        .collect()
}

fn give(living: &mut Living, effects: &Value) {
    for (name, amplifier) in effects.as_object().into_iter().flatten() {
        let effect = match name.as_str() {
            "strength" => Effect::Strength,
            "weakness" => Effect::Weakness,
            "haste" => Effect::Haste,
            "mining_fatigue" => Effect::MiningFatigue,
            "blindness" => Effect::Blindness,
            "resistance" => Effect::Resistance,
            "absorption" => Effect::Absorption,
            other => panic!("unknown effect {other}"),
        };
        let amplifier = u8::try_from(amplifier.as_u64().unwrap()).unwrap();
        living.add_effect(EffectInstance::new(effect, amplifier, 600));
    }
}

fn wear(living: &mut Living, pieces: &Value) {
    let worn = &mut living.equipment;
    for (slot, piece) in pieces.as_object().into_iter().flatten() {
        let item = piece["item"].as_str().unwrap();
        if let Some(stats) = armor(item) {
            worn.armor += f64::from(stats.armor);
            worn.toughness += f64::from(stats.toughness);
        } else {
            assert_eq!(item, "elytra", "not armour");
        }
        worn.helmet |= slot == "head";
        worn.enchantments.extend(enchantments(piece));
    }
}

impl Fight {
    pub fn new(case: &Value) -> Self {
        let (by, on) = (&case["attacker"], &case["victim"]);
        let mob = by["type"].as_str().is_some_and(|t| t != "player");
        let (mut attacker, ..) = entity(by["type"].as_str().unwrap_or("player"));
        give(&mut attacker, &by["effects"]);
        let (mut victim, width, height) = entity(on["type"].as_str().unwrap_or("player"));
        wear(&mut victim, &on["armor"]);
        give(&mut victim, &on["effects"]);
        let others = case["bystanders"].as_array().into_iter().flatten();
        let others = others.map(|at| {
            let coordinate = |i: usize| at[i].as_f64().unwrap() + 0.5;
            Bystander {
                body: entity("pig").0,
                position: [coordinate(0), ATTACKER[1], coordinate(1)],
            }
        });
        Self {
            difficulty: super::difficulty(case["difficulty"].as_str()),
            attacker,
            mob,
            weapon: by["weapon"].as_str().map(|id| weapon(id).unwrap()),
            enchantments: enchantments(by),
            since: RESTED,
            victim,
            victim_box: body_box(VICTIM, width, height),
            shield: on["shield"].as_u64().map(|t| u32::try_from(t).unwrap()),
            others: others.collect(),
        }
    }

    fn tick(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.since += 1;
            self.victim.tick_invulnerability();
            for other in &mut self.others {
                other.body.tick_invulnerability();
            }
            self.shield = self.shield.map(|raised| raised + 1);
        }
    }

    fn state(&self, hit: &Value) -> AttackState<'_> {
        let falling = hit["falling"].as_bool().unwrap_or(false);
        AttackState {
            attacker: &self.attacker,
            base_damage: if self.mob { 3.0 } else { 1.0 },
            changes: &[],
            base_knockback: 0.0,
            weapon: self.weapon.as_ref(),
            enchantments: &self.enchantments,
            ticks_since_reset: if self.mob { u32::MAX } else { self.since },
            sprinting: hit["sprinting"].as_bool().unwrap_or(false),
            on_ground: !falling,
            fall_distance: if falling { 1.0 } else { 0.0 },
            climbing: false,
            in_water: false,
            riding: false,
            horizontal_speed_sq: 0.0,
            movement_speed: 0.1,
        }
    }

    fn source(&self, data: &CombatData) -> Source {
        let (kind, cause) = if self.mob {
            ("mob_attack", Cause::Mob)
        } else {
            ("player_attack", Cause::Player)
        };
        Source::melee(data.kind(kind).unwrap(), cause, ATTACKER)
    }

    fn prepare(&self, data: &CombatData, swing: &Swing) -> Option<PendingHit> {
        let source = Source {
            armor_effectiveness: swing.armor_effectiveness,
            disable_blocking_seconds: swing.disable_blocking_seconds,
            ..self.source(data)
        };
        let stance = Stance {
            position: VICTIM,
            head_yaw: 180.0,
            raised_shield: self.shield,
        };
        self.victim
            .prepare(data, source, swing.damage, &stance, self.difficulty)
    }

    /// Waits for the ticks of the hit, then swings.
    pub fn hit(&mut self, data: &CombatData, hit: &Value) {
        self.tick(u32::try_from(hit["ticks"].as_u64().unwrap_or(0)).unwrap());
        let Some(swing) = swing(data, &self.state(hit), &self.victim) else {
            self.since = 0;
            return;
        };
        let pending = self.prepare(data, &swing);
        let swept = self.swept(data, hit, &swing);
        self.since = 0;
        let Some(pending) = pending else {
            return;
        };
        if pending.shield.is_some_and(|s| s.disable_ticks > 0) {
            self.shield = None;
        }
        if !self.victim.apply(data, &pending).success || !swing.sweep {
            return;
        }
        let source = self.source(data);
        for (index, damage) in swept {
            let other = &mut self.others[index].body;
            let stance = Stance::default();
            if let Some(hit) = other.prepare(data, source, damage, &stance, self.difficulty) {
                other.apply(data, &hit);
            }
        }
    }

    /// The bystanders that a sweep of this swing reaches, and what it does to each.
    fn swept(&self, data: &CombatData, hit: &Value, swing: &Swing) -> Vec<(usize, f32)> {
        let state = self.state(hit);
        let reached = self.others.iter().enumerate().filter(|(_, o)| {
            let body = body_box(o.position, 0.9, 0.9);
            in_sweep_range(ATTACKER, self.victim_box, body, o.position)
        });
        reached
            .map(|(i, o)| (i, sweep_damage(data, &state, swing, &o.body)))
            .collect()
    }
}
