//! A blow that lands: the stages, `orewyn:player/damage`, and what the clients are told.

use crate::model::GameMode;

use crate::kernel::combat::{Cause, PendingHit, Source, Stance};
use crate::kernel::events::chain::{Applied, New};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::{Body, DamageCall, Datum};
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The event of a player that is about to be hurt.
const DAMAGE: &str = "orewyn:player/damage";

/// The stage fields are thousandths, as events carry no floats.
const MILLI: f32 = 1000.0;

/// What a projectile does to the player that it hits.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Projectile {
    pub attacker: Option<EntityId>,
    pub velocity: [f64; 3],
    /// The damage type, such as `arrow`.
    pub kind: &'static str,
    pub amount: f32,
    /// It knocks back also when it does no damage.
    pub knocks_back: bool,
    /// A push along the ground on top of the knockback.
    pub shove: Option<[f64; 2]>,
}

/// Extra knockback along a yaw.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Push {
    pub power: f64,
    pub yaw: f32,
}

/// One hit that may happen.
#[derive(Debug, Clone)]
pub(crate) struct Blow {
    pub target: EntityId,
    pub source: Source,
    pub amount: f32,
    pub attacker: Option<EntityId>,
    pub push: Option<Push>,
    /// A velocity along the ground that is added after the knockback.
    pub shove: Option<[f64; 2]>,
    /// A critical hit, of the magic kind when true.
    pub critical: Option<bool>,
    pub stops_sprint: bool,
    /// The swing that costs the attacker food; its sweep blows do not cost again.
    pub exhausts: bool,
    /// The blows that follow when this one counts.
    pub sweep: Vec<Blow>,
}

impl Blow {
    pub(crate) fn new(target: EntityId, source: Source, amount: f32) -> Self {
        Self {
            target,
            source,
            amount,
            attacker: None,
            push: None,
            shove: None,
            critical: None,
            stops_sprint: false,
            exhausts: false,
            sweep: Vec::new(),
        }
    }
}

impl State {
    /// What `attacker` threw or shot hits `target`, from the way `velocity`. Returns whether
    /// it can hurt the target now.
    pub(crate) fn projectile_hit(&mut self, target: EntityId, hit: &Projectile) -> bool {
        let Some(at) = self.parts.positions.get(&target).map(Position::block) else {
            return false;
        };
        let [vx, _, vz] = hit.velocity;
        let behind = [at[0] - vx, at[1], at[2] - vz];
        let data = self.player_settings.combat.as_ref();
        let Some(kind) = data.and_then(|d| d.kind(hit.kind)) else {
            return false;
        };
        let source = Source {
            cause: if hit.attacker.is_some() {
                Cause::Player
            } else {
                Cause::Environment
            },
            position: Some(behind),
            zero_knocks_back: hit.knocks_back,
            ..Source::environment(kind)
        };
        let mut blow = Blow::new(target, source, hit.amount);
        blow.attacker = hit.attacker;
        blow.shove = hit.shove;
        let hurts = self.prepare_blow(&blow).is_some();
        self.strike(blow);
        hurts
    }

    /// The landing of a thrown pearl costs its thrower 5 health and ends their fall.
    pub(crate) fn pearl_landed(&mut self, player: EntityId) {
        self.fighter(player).peak = None;
        self.exposure(player).fallen = 0.0;
        self.harm(player, "ender_pearl", 5.0);
    }

    /// Deals a blow: now, or after the plugins decided when one watches.
    pub(crate) fn strike(&mut self, blow: Blow) {
        if self.watched(DAMAGE) {
            self.melee.asked.push(blow);
        } else {
            self.land(&blow, None);
        }
    }

    /// Hurts a player by its surroundings, through the same event and stages as a hit.
    pub(crate) fn harm(&mut self, player: EntityId, kind: &str, amount: f32) {
        let data = self.player_settings.combat.as_ref();
        if let Some(kind) = data.and_then(|d| d.kind(kind)) {
            self.strike(Blow::new(player, Source::environment(kind), amount));
        }
    }

    /// The hit of a blow against the target as it is now.
    pub(super) fn prepare_blow(&mut self, blow: &Blow) -> Option<PendingHit> {
        if self.deaths.is_dead(blow.target) {
            return None;
        }
        let data = self.player_settings.combat.clone()?;
        let at = *self.parts.positions.get(&blow.target)?;
        let mode = self
            .worlds
            .client_of(blow.target)
            .map(|c| c.mode)
            .unwrap_or_default();
        let equipment = self.equipment_of(blow.target);
        let raised = self.raised_shield(blow.target);
        let tick = self.tick;
        let world = self.members.get(&blow.target)?.clone();
        let difficulty = self.difficulty_of(&world);
        let fighter = self.fighter(blow.target);
        fighter.living.equipment = equipment;
        fighter.living.traits.invulnerable =
            matches!(mode, GameMode::Creative | GameMode::Spectator);
        let stance = Stance {
            position: at.block(),
            head_yaw: at.yaw,
            raised_shield: raised.map(|since| u32::try_from(tick - since).unwrap_or(u32::MAX)),
        };
        fighter
            .living
            .prepare(&data, blow.source, blow.amount, &stance, difficulty)
    }

    /// The events of the blows that the last tick held back.
    pub(crate) fn damage_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.melee.asked)
            .into_iter()
            .filter_map(|blow| {
                let hit = self.prepare_blow(&blow)?;
                let data = self.player_settings.combat.clone()?;
                let world = self.members.get(&blow.target)?.clone();
                self.melee.numbered += 1;
                let seq = self.melee.numbered;
                let s = hit.stages;
                let call = DamageCall {
                    player: self.handles.ensure(blow.target),
                    attacker: blow.attacker.map(|a| self.handles.ensure(a)),
                    kind: format!("minecraft:{}", data.damage_type(blow.source.kind)?.name),
                    seq,
                    damage: milli(s.damage),
                    armor: milli(s.armor),
                    toughness: milli(s.toughness),
                    armor_effectiveness: milli(s.armor_effectiveness),
                    resistance: i64::from(s.resistance),
                    protection: milli(s.protection),
                    absorption: milli(s.absorption),
                };
                let region = self.parts.region_of(blow.target).map(|(_, k)| *k);
                self.melee.waiting.insert(seq, blow);
                Some(New {
                    event: DAMAGE.to_owned(),
                    world,
                    region,
                    body: Body::Damage(call),
                    reply: None,
                })
            })
            .collect()
    }

    /// Lands a blow that nothing cancelled, with the stages that the plugins settled on.
    pub(crate) fn apply_damage(&mut self, call: &DamageCall, res: &Resolution) -> Applied {
        let Some(blow) = self.melee.waiting.remove(&call.seq) else {
            return Applied::Refused("the player left".to_owned());
        };
        self.land(&blow, Some((call, res)));
        Applied::Ok(Vec::new())
    }

    /// A cancelled blow is forgotten.
    pub(crate) fn drop_damage(&mut self, call: &DamageCall) {
        self.melee.waiting.remove(&call.seq);
    }
}

#[expect(clippy::cast_possible_truncation, reason = "bounded game numbers")]
fn milli(value: f32) -> i64 {
    (value * MILLI).round() as i64
}

/// Puts the decided stages into the hit. A field that nobody decided keeps its value.
pub(super) fn decide(hit: &mut PendingHit, call: &DamageCall, res: &Resolution) {
    let stages = &mut hit.stages;
    for field in &res.fields {
        let Some(&Datum::Int(value)) = field.values.first() else {
            continue;
        };
        #[expect(clippy::cast_precision_loss, reason = "clamped by the field's bounds")]
        let real = value as f32 / MILLI;
        match field.field.as_str() {
            "damage" if value != call.damage => stages.damage = real,
            "armor" if value != call.armor => stages.armor = real,
            "toughness" if value != call.toughness => stages.toughness = real,
            "armor-effectiveness" if value != call.armor_effectiveness => {
                stages.armor_effectiveness = real;
            }
            "resistance" => stages.resistance = u32::try_from(value).unwrap_or(0),
            "protection" if value != call.protection => stages.protection = real,
            "absorption" if value != call.absorption => stages.absorption = real,
            _ => {}
        }
    }
}
