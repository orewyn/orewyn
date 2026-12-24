//! Effects, falling and experience.

use orewyn::kernel::combat::{
    Effect, EffectAction, EffectInstance, Experience, INFINITE, Living, Traits, death_experience,
    fall_damage, orb_values, points_for_next_level,
};

use super::{close, hurt};

/// Runs effect ticks, applying heals and damage straight to health.
fn run(living: &mut Living, ticks: u32) -> Vec<EffectAction> {
    let mut actions = Vec::new();
    for _ in 0..ticks {
        living.tick_effects(0, &mut |l, action| {
            match action {
                EffectAction::Heal(x) => l.heal(x),
                EffectAction::Magic(x) | EffectAction::Wither(x) => l.health -= x,
                EffectAction::Exhaust(_) | EffectAction::Feed(_) => {}
            }
            actions.push(action);
        });
    }
    actions
}

#[test]
fn effects_tick_at_vanilla_intervals() {
    for (effect, amplifier, count) in [
        (Effect::Regeneration, 0, 2),
        (Effect::Regeneration, 1, 4),
        (Effect::Poison, 0, 4),
        (Effect::Poison, 1, 8),
        (Effect::Wither, 0, 2),
        (Effect::Hunger, 0, 100),
    ] {
        let mut living = hurt(10.0);
        living.add_effect(EffectInstance::new(effect, amplifier, 100));
        assert_eq!(run(&mut living, 120).len(), count, "{effect:?} {amplifier}");
        assert!(!living.has(effect));
    }
}

#[test]
fn poison_leaves_one_health_and_wither_kills() {
    let mut living = hurt(3.0);
    living.add_effect(EffectInstance::new(Effect::Poison, 1, 1000));
    run(&mut living, 1000);
    assert_eq!(living.health, 1.0);
    living.add_effect(EffectInstance::new(Effect::Wither, 0, INFINITE));
    living.tick_effects(40, &mut |l, _| l.health -= 1.0);
    assert!(living.is_dead());
}

#[test]
fn a_stronger_shorter_effect_hides_the_longer_one() {
    let mut living = hurt(20.0);
    living.add_effect(EffectInstance::new(Effect::HealthBoost, 0, 100));
    living.add_effect(EffectInstance::new(Effect::HealthBoost, 1, 10));
    assert!(!living.add_effect(EffectInstance::new(Effect::HealthBoost, 0, 5)));
    assert_eq!(living.max_health(), 28.0);
    living.health = 28.0;
    run(&mut living, 10);
    assert_eq!((living.max_health(), living.health), (24.0, 24.0));
    assert_eq!(
        living.effects.get(Effect::HealthBoost).unwrap().duration,
        90
    );
    living.remove_effect(Effect::HealthBoost);
    assert_eq!(living.health, 20.0);
}

#[test]
fn instant_effects_are_inverted_for_the_undead() {
    let living = hurt(20.0);
    let undead = Living::new(
        20.0,
        Traits {
            inverted_heal_and_harm: true,
            ..Traits::default()
        },
    );
    let get = |l: &Living, e, scale| l.instant_effect(e, 1, scale);
    assert_eq!(
        get(&living, Effect::InstantHealth, None),
        Some(EffectAction::Heal(8.0))
    );
    assert_eq!(
        get(&living, Effect::InstantDamage, None),
        Some(EffectAction::Magic(12.0))
    );
    assert_eq!(
        get(&undead, Effect::InstantHealth, None),
        Some(EffectAction::Magic(12.0))
    );
    assert_eq!(
        get(&living, Effect::InstantDamage, Some(0.3)),
        Some(EffectAction::Magic(4.0))
    );
    assert_eq!(get(&living, Effect::Speed, None), None);
}

#[test]
fn falls_hurt_past_three_blocks() {
    let mut living = hurt(20.0);
    assert_eq!(fall_damage(&living, 3.0, 1.0), 0.0);
    assert_eq!(fall_damage(&living, 10.0, 1.0), 7.0);
    assert_eq!(fall_damage(&living, 10.0, 0.2), 1.0);
    living.add_effect(EffectInstance::new(Effect::JumpBoost, 1, 100));
    assert_eq!(fall_damage(&living, 10.0, 1.0), 5.0);
    living.traits.fall_immune = true;
    assert_eq!(fall_damage(&living, 100.0, 1.0), 0.0);
}

#[test]
fn death_drops_experience_as_orbs() {
    assert_eq!(death_experience(5, false, false), 35);
    assert_eq!(death_experience(30, false, false), 100);
    assert_eq!(death_experience(30, true, false), 0);
    assert_eq!(death_experience(30, false, true), 0);
    assert_eq!(orb_values(100).collect::<Vec<_>>(), [73, 17, 7, 3]);
    assert_eq!(
        [0, 14, 15, 29, 30, 31].map(points_for_next_level),
        [7, 35, 37, 107, 112, 121]
    );
    let mut bar = Experience::default();
    bar.give(17);
    assert_eq!((bar.level, bar.total), (2, 17));
    close(bar.progress, 1.0 / 11.0);
}
