use super::*;
use crate::rules::game_rules::{KEEP_INVENTORY, MAX_SNOW_ACCUMULATION_HEIGHT, RANDOM_TICK_SPEED};

#[test]
fn a_new_world_has_the_defaults() {
    let rules = GameRules::default();
    for rule in GameRule::ALL {
        assert_eq!(rules.value(rule), rule.default_value(), "{}", rule.id());
    }
    assert!(!rules.bool(KEEP_INVENTORY));
    assert_eq!(rules.int(RANDOM_TICK_SPEED), 3);
}

#[test]
fn a_change_is_an_event_once() {
    let mut rules = GameRules::default();
    let rule = KEEP_INVENTORY.rule();
    let change = rules.set(rule, RuleValue::Bool(true)).unwrap().unwrap();
    assert_eq!(change.old, RuleValue::Bool(false));
    assert_eq!(change.new, RuleValue::Bool(true));
    assert_eq!(rules.set(rule, RuleValue::Bool(true)), Ok(None));
    assert!(rules.bool(KEEP_INVENTORY));
}

#[test]
fn bad_values_are_refused_and_change_nothing() {
    let mut rules = GameRules::default();
    let rule = MAX_SNOW_ACCUMULATION_HEIGHT.rule();
    for v in [-1, 9] {
        assert_eq!(
            rules.set(rule, RuleValue::Int(v)),
            Err(RuleError::OutOfRange(rule, v))
        );
    }
    assert_eq!(
        rules.set(rule, RuleValue::Bool(true)),
        Err(RuleError::WrongType(rule))
    );
    assert_eq!(rules, GameRules::default());
}

#[test]
fn ids_name_rules_with_and_without_the_namespace() {
    for rule in GameRule::ALL {
        assert_eq!(GameRule::from_id(rule.id()), Some(rule));
    }
    assert_eq!(
        GameRule::from_id("keep_inventory"),
        Some(KEEP_INVENTORY.rule())
    );
    assert_eq!(GameRule::from_id("pack:keep_inventory"), None);
}
