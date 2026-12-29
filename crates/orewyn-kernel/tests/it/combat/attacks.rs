//! Cooldown, sweeping and sprint knockback.

use orewyn_kernel::combat::{
    Aabb, AttackState, Effect, EffectInstance, Enchant, Enchantment, Living, Traits,
    in_sweep_range, sweep_damage, swing, weapon,
};

use super::{close, data};

fn state(attacker: &Living) -> AttackState<'_> {
    AttackState {
        attacker,
        base_damage: 1.0,
        changes: &[],
        base_knockback: 0.0,
        weapon: None,
        enchantments: &[],
        ticks_since_reset: 100,
        sprinting: false,
        on_ground: true,
        fall_distance: 0.0,
        climbing: false,
        in_water: false,
        riding: false,
        horizontal_speed_sq: 0.0,
        movement_speed: 0.1,
    }
}

#[test]
fn the_cooldown_follows_attack_speed() {
    let mut attacker = Living::new(20.0, Traits::default());
    let sword = weapon("iron_sword").unwrap();
    close(state(&attacker).cooldown_ticks(), 5.0);
    close(
        AttackState {
            weapon: Some(&sword),
            ..state(&attacker)
        }
        .cooldown_ticks(),
        12.5,
    );
    close(
        AttackState {
            ticks_since_reset: 2,
            ..state(&attacker)
        }
        .strength(),
        0.5,
    );
    attacker.add_effect(EffectInstance::new(Effect::Haste, 1, 100));
    close(state(&attacker).cooldown_ticks(), 20.0 / 4.8);
    attacker.effects.clear();
    attacker.add_effect(EffectInstance::new(Effect::MiningFatigue, 0, 100));
    close(state(&attacker).cooldown_ticks(), 20.0 / 3.6);
}

#[test]
fn a_full_standing_sword_hit_sweeps() {
    let attacker = Living::new(20.0, Traits::default());
    let target = Living::new(20.0, Traits::default());
    let sword = weapon("diamond_sword").unwrap();
    let edge = [Enchantment {
        kind: Enchant::SweepingEdge,
        level: 3,
    }];
    let still = AttackState {
        weapon: Some(&sword),
        ..state(&attacker)
    };
    let hit = swing(data(), &still, &target).unwrap();
    assert!(hit.sweep);
    close(sweep_damage(data(), &still, &hit, &target), 1.0);
    let edged = AttackState {
        enchantments: &edge,
        ..still
    };
    close(
        sweep_damage(data(), &edged, &hit, &target),
        1.0 + 0.75 * 7.0,
    );
    for other in [
        AttackState {
            sprinting: true,
            ..still
        },
        AttackState {
            on_ground: false,
            ..still
        },
        AttackState {
            horizontal_speed_sq: 0.07,
            ..still
        },
        AttackState {
            ticks_since_reset: 5,
            ..still
        },
        AttackState {
            weapon: None,
            ..still
        },
    ] {
        assert!(!swing(data(), &other, &target).unwrap().sweep);
    }
}

#[test]
fn sprinting_and_the_enchantment_add_knockback() {
    let attacker = Living::new(20.0, Traits::default());
    let target = Living::new(20.0, Traits::default());
    let push = [Enchantment {
        kind: Enchant::Knockback,
        level: 2,
    }];
    let sprint = AttackState {
        sprinting: true,
        enchantments: &push,
        ..state(&attacker)
    };
    let hit = swing(data(), &sprint, &target).unwrap();
    assert!(hit.sprint_knockback);
    close(hit.knockback, 1.5);
    let early = AttackState {
        ticks_since_reset: 1,
        ..sprint
    };
    close(swing(data(), &early, &target).unwrap().knockback, 1.0);
}

/// An attacker in the air on the way down.
fn falling(a: &Living) -> AttackState<'_> {
    AttackState {
        on_ground: false,
        fall_distance: 1.0,
        ..state(a)
    }
}

#[test]
fn a_blind_attacker_cannot_crit_and_a_harmless_swing_is_nothing() {
    let mut attacker = Living::new(20.0, Traits::default());
    let target = Living::new(20.0, Traits::default());
    assert!(
        swing(data(), &falling(&attacker), &target)
            .unwrap()
            .critical
    );
    attacker.add_effect(EffectInstance::new(Effect::Blindness, 0, 100));
    assert!(
        !swing(data(), &falling(&attacker), &target)
            .unwrap()
            .critical
    );
    attacker.add_effect(EffectInstance::new(Effect::Weakness, 0, 100));
    assert_eq!(swing(data(), &state(&attacker), &target), None);
}

#[test]
fn the_sweep_reaches_the_neighbours_of_the_target() {
    let body = |x: f64| Aabb {
        min: [x - 0.3, 0.0, -0.3],
        max: [x + 0.3, 1.8, 0.3],
    };
    let target = body(2.0);
    assert!(in_sweep_range([0.0; 3], target, body(2.5), [2.5, 0.0, 0.0]));
    // Inside the grown box, but 3 blocks from the attacker.
    assert!(!in_sweep_range(
        [0.0; 3],
        target,
        body(3.0),
        [3.0, 0.0, 0.0]
    ));
    // Near the attacker, but outside the grown box.
    assert!(!in_sweep_range(
        [0.0; 3],
        target,
        body(0.0),
        [0.0, 0.0, 0.0]
    ));
}
