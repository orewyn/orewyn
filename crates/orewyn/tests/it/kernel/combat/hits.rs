//! Invulnerability, stages, absorption, shields, knockback and death.

use orewyn::kernel::combat::{
    ATTACK_DEFAULT, Cause, DamageTag, Difficulty, Effect, EffectInstance, Living, Source, Stance,
    Traits, knockback,
};

use super::{close, data, source};

fn player() -> Living {
    Living::new(
        20.0,
        Traits {
            player: true,
            ..Traits::default()
        },
    )
}

fn hit(target: &mut Living, source: Source, amount: f32, stance: &Stance) -> Option<f32> {
    let pending = target.prepare(data(), source, amount, stance, Difficulty::Normal)?;
    Some(target.apply(data(), &pending).resolved.health)
}

#[test]
fn tags_come_from_the_data() {
    let data = data();
    let fall = data.kind("minecraft:fall").unwrap();
    assert!(data.is(fall, DamageTag::BypassesArmor));
    // A nested tag: everything that bypasses armour bypasses shields.
    assert!(data.is(fall, DamageTag::BypassesShield));
    let arrow = data.kind("arrow").unwrap();
    assert!(!data.is(arrow, DamageTag::BypassesShield));
    close(data.damage_type(arrow).unwrap().exhaustion, 0.1);
}

#[test]
fn invulnerability_takes_only_the_excess_for_half_a_second() {
    let mut target = player();
    let generic = source("generic");
    let here = Stance::default();
    assert_eq!(hit(&mut target, generic, 4.0, &here), Some(4.0));
    assert_eq!(hit(&mut target, generic, 4.0, &here), None);
    let pending = target
        .prepare(data(), generic, 6.0, &here, Difficulty::Normal)
        .unwrap();
    let outcome = target.apply(data(), &pending);
    assert_eq!(outcome.resolved.health, 2.0);
    assert!(!outcome.knockback);
    for _ in 0..9 {
        target.tick_invulnerability();
    }
    assert_eq!(hit(&mut target, generic, 6.0, &here), None);
    target.tick_invulnerability();
    assert_eq!(hit(&mut target, generic, 1.0, &here), Some(1.0));
}

#[test]
fn a_dropped_hit_changes_nothing_and_stages_can_be_changed() {
    let mut target = player();
    target.equipment.armor = 20.0;
    let attack = source("player_attack");
    let mut pending = target
        .prepare(data(), attack, 10.0, &Stance::default(), Difficulty::Normal)
        .unwrap();
    assert_eq!(target, {
        let mut fresh = player();
        fresh.equipment.armor = 20.0;
        fresh
    });
    pending.stages.armor = 0.0;
    pending.stages.resistance = 1;
    pending.stages.protection = 5.0;
    pending.stages.absorption = 1.0;
    let resolved = target.apply(data(), &pending).resolved;
    close(resolved.after_armor, 10.0);
    close(resolved.after_resistance, 8.0);
    close(resolved.after_protection, 6.4);
    close(resolved.health, 5.4);
}

#[test]
fn absorption_is_lost_first_and_its_effect_ends_with_it() {
    let mut target = player();
    target.add_effect(EffectInstance::new(Effect::Absorption, 0, 100));
    assert_eq!(target.absorption, 4.0);
    assert_eq!(
        hit(&mut target, source("generic"), 6.0, &Stance::default()),
        Some(2.0)
    );
    assert_eq!((target.health, target.absorption), (18.0, 0.0));
    target.tick_effects(0, &mut |_, _| {});
    assert!(!target.has(Effect::Absorption));
}

#[test]
fn death_is_reported_and_the_dead_take_no_hits() {
    let mut target = player();
    let pending = target
        .prepare(
            data(),
            source("out_of_world"),
            40.0,
            &Stance::default(),
            Difficulty::Normal,
        )
        .unwrap();
    assert!(target.apply(data(), &pending).died);
    assert!(target.is_dead());
    target.invulnerable_ticks = 0;
    assert_eq!(
        hit(&mut target, source("generic"), 1.0, &Stance::default()),
        None
    );
}

#[test]
fn a_raised_shield_blocks_from_the_front_after_five_ticks() {
    let kind = data().kind("player_attack").unwrap();
    // South of a victim that looks south (yaw 0).
    let mut front = Source::melee(kind, Cause::Player, [0.0, 0.0, 2.0]);
    front.disable_blocking_seconds = 5.0;
    let behind = Source {
        position: Some([0.0, 0.0, -2.0]),
        ..front
    };
    let raised = |ticks| Stance {
        raised_shield: Some(ticks),
        ..Stance::default()
    };

    let mut target = player();
    let pending = target
        .prepare(data(), front, 8.0, &raised(5), Difficulty::Normal)
        .unwrap();
    let shield = pending.shield.expect("blocked");
    assert_eq!(
        (shield.blocked, shield.item_damage, shield.disable_ticks),
        (8.0, 9, 100)
    );
    assert!(!shield.knock_attacker);
    let outcome = target.apply(data(), &pending);
    assert!(!outcome.success && !outcome.knockback);
    assert_eq!(target.health, 20.0);

    assert_eq!(hit(&mut player(), front, 8.0, &raised(4)), Some(8.0));
    assert_eq!(hit(&mut player(), behind, 8.0, &raised(5)), Some(8.0));
    assert_eq!(
        hit(&mut player(), source("fall"), 8.0, &raised(5)),
        Some(8.0)
    );
    let pierced = Source {
        piercing: true,
        ..front
    };
    assert_eq!(hit(&mut player(), pierced, 8.0, &raised(5)), Some(8.0));
}

#[test]
fn knockback_halves_the_motion_and_pushes_away() {
    let mut random = || 0.5;
    let mut velocity = [0.2, -0.1, 0.0];
    assert!(knockback(
        &mut velocity,
        true,
        ATTACK_DEFAULT,
        0.0,
        (3.0, 0.0),
        &mut random
    ));
    assert!((velocity[0] - (0.1 - ATTACK_DEFAULT)).abs() < 1.0e-9);
    assert!((velocity[1] - (ATTACK_DEFAULT - 0.05)).abs() < 1.0e-9);

    let mut airborne = [0.0, -0.3, 0.0];
    assert!(knockback(
        &mut airborne,
        false,
        1.0,
        0.5,
        (0.0, -1.0),
        &mut random
    ));
    assert_eq!(airborne, [0.0, -0.3, 0.5]);
    assert!(!knockback(
        &mut airborne,
        false,
        1.0,
        1.0,
        (0.0, -1.0),
        &mut random
    ));

    // A source on top of the victim, with a generator that gives no direction.
    let mut still = [0.0; 3];
    assert!(knockback(
        &mut still,
        false,
        1.0,
        0.0,
        (0.0, 0.0),
        &mut random
    ));
    assert_eq!(still, [0.0; 3]);
}

#[test]
fn sources_say_whether_they_knock_back() {
    for (kind, expected) in [("player_attack", true), ("fall", false)] {
        let mut target = player();
        let pending = target
            .prepare(
                data(),
                source(kind),
                1.0,
                &Stance::default(),
                Difficulty::Normal,
            )
            .unwrap();
        let outcome = target.apply(data(), &pending);
        assert_eq!(outcome.knockback, expected, "{kind}");
        close(outcome.exhaustion, if expected { 0.1 } else { 0.0 });
    }
}
