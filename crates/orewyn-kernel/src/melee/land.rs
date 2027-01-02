//! What a blow that lands does: health, the flash, knockback, shields and the sweep.

use crate::kernel::hunger::Exertion;
use crate::model::{CombatCommand, Hurt, PlayerCommand};

use crate::kernel::combat::{self, ATTACK_DEFAULT, Outcome, PendingHit, knockback};
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::DamageCall;
use crate::kernel::tick::State;

use super::ask::decide;
use super::blow::{Blow, Push};

/// A velocity of gravity alone, which a client that stands has.
const RESTING: f64 = -0.078_4;

impl State {
    pub(super) fn land(&mut self, blow: &Blow, decided: Option<(&DamageCall, &Resolution)>) {
        let Some(mut hit) = self.prepare_blow(blow) else {
            return;
        };
        if let Some((call, res)) = decided {
            decide(&mut hit, call, res);
        }
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let living = &mut self.fighter(blow.target).living;
        let before = living.health;
        let outcome = living.apply(&data, &hit);
        let lost = before - living.health;
        let fatal = living.is_dead();
        // Before the shield can be disabled, which lowers it.
        self.wear_gear(&data, blow, &hit);
        let kind = data.damage_type(blow.source.kind);
        let kind = kind.map(combat::DamageType::id);
        self.exhaust(blow.target, Exertion::Hurt, outcome.exhaustion);
        if let Some(attacker) = blow.attacker.filter(|_| blow.exhausts && outcome.success) {
            self.exhaust(attacker, Exertion::Attack, combat::ATTACK_EXHAUSTION);
        }
        self.tell_damage(blow, &hit, &outcome, lost);
        self.send_vitals(blow.target);
        self.show_hurt(blow, kind.unwrap_or_default());
        self.react_to(blow, &hit, &outcome);
        if outcome.success {
            self.wear_weapon(blow);
        }
        // As vanilla, one that the shield stops fully is told too.
        let blocked = hit.shield.is_some();
        if outcome.success || blocked {
            let taken = outcome.resolved.health + outcome.resolved.absorbed;
            self.hit_deeds(blow, taken, blocked);
        }
        if outcome.success {
            self.after_hit(blow);
            let living = self.living(blow.target);
            let (effects, health) = (living.effects.clone(), living.health);
            self.infest(blow.target, &effects, health);
            self.strike_sweep(blow);
        }
        if fatal {
            self.die(blow.target, blow.source, blow.slayer.clone());
        }
        if outcome.success {
            self.on_hit(blow);
        }
    }

    /// The victim and everyone who sees it get the flash and the sound.
    fn show_hurt(&mut self, blow: &Blow, kind: String) {
        let Some(at) = self.activity.positions.get(&blow.target).copied() else {
            return;
        };
        let hurt = Hurt {
            kind,
            attacker: blow.attacker.map(|a| a.0),
            critical: blow.critical,
        };
        let yaw = blow.source.position.map_or(0.0, |from| {
            let angle = libm::atan2(from[2] - at.z, from[0] - at.x).to_degrees();
            #[expect(clippy::cast_possible_truncation, reason = "an angle in degrees")]
            let tilt = angle as f32 - at.yaw;
            tilt
        });
        self.send_command(
            blow.target,
            PlayerCommand::Combat(CombatCommand::Hurt {
                hurt: hurt.clone(),
                yaw,
            }),
        );
        self.tracking.hurt(blow.target, hurt);
    }

    /// Knockback of both sides, a disabled shield and a stopped sprint.
    fn react_to(&mut self, blow: &Blow, hit: &PendingHit, outcome: &Outcome) {
        if let Some(disable) = hit.shield.map(|s| s.disable_ticks).filter(|t| *t > 0) {
            // As vanilla, a disabled shield is one on cooldown.
            if let Some((_, hand)) = self.fighter(blow.target).raised.take()
                && let Some(stack) = self.stack_in(blow.target, hand.slot())
            {
                let group = self.cooldown_group(&stack);
                self.set_cooldown(blow.target, &group, disable);
            }
        }
        // A spear knocks back through a raised shield too.
        let push = blow.push.filter(|p| outcome.success || p.thrust);
        let shove = blow.shove.filter(|_| outcome.success);
        if outcome.knockback || push.is_some() || shove.is_some() {
            self.knock(blow, outcome.knockback, push);
        }
        if blow.stops_sprint
            && outcome.success
            && let Some(attacker) = blow.attacker
        {
            self.body(attacker).stance.sprinting = false;
        }
    }

    fn knock(&mut self, blow: &Blow, default: bool, push: Option<Push>) {
        let Some(at) = self.activity.positions.get(&blow.target).copied() else {
            return;
        };
        let on_ground = self.bodies.get(&blow.target).is_some_and(|b| b.on_ground);
        let resistance = self
            .fighter(blow.target)
            .living
            .equipment
            .knockback_resistance;
        let struck = Struck {
            at: at.block(),
            on_ground,
            resistance,
        };
        if let Some(velocity) = velocity_of(blow, &struck, default, push) {
            self.send_command(
                blow.target,
                PlayerCommand::Combat(CombatCommand::Velocity(velocity)),
            );
        }
    }
}

/// What a blow knocks back.
pub(crate) struct Struck {
    pub at: [f64; 3],
    pub on_ground: bool,
    pub resistance: f64,
}

/// The velocity that a blow gives its target; `None` when it does not move it.
pub(crate) fn velocity_of(
    blow: &Blow,
    struck: &Struck,
    default: bool,
    push: Option<Push>,
) -> Option<[f64; 3]> {
    let Struck {
        at,
        on_ground,
        resistance,
    } = *struck;
    let mut velocity = [0.0, RESTING, 0.0];
    // Only a source on top of the victim draws numbers: a fixed direction does.
    let mut draw = 0.0;
    let mut random = || {
        draw = (draw + 0.37_f64).fract();
        draw
    };
    let mut moved = false;
    if default && let Some(from) = blow.source.position {
        let toward = (from[0] - at[0], from[2] - at[2]);
        moved |= knockback(
            &mut velocity,
            on_ground,
            ATTACK_DEFAULT,
            resistance,
            toward,
            &mut random,
        );
    }
    if let Some(Push { power, yaw, thrust }) = push {
        let yaw = f64::from(yaw * 0.017_453_292);
        let toward = (f64::from(combat::sin(yaw)), f64::from(-combat::cos(yaw)));
        for power in thrust.then_some(ATTACK_DEFAULT).into_iter().chain([power]) {
            moved |= knockback(
                &mut velocity,
                on_ground,
                power,
                resistance,
                toward,
                &mut random,
            );
        }
    }
    if let Some([x, z]) = blow.shove {
        let taken = 1.0 - resistance;
        velocity = [
            velocity[0] + x * taken,
            velocity[1] + 0.1,
            velocity[2] + z * taken,
        ];
        moved |= taken > 0.0;
    }
    moved.then_some(velocity)
}
