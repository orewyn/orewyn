use super::*;
use crate::kernel::worlds::Sight;

#[test]
fn a_viewer_differs_from_everyone_until_everyone_is_set_again() {
    let (ann, bob) = (Uuid::from_u128(1), Uuid::from_u128(2));
    let who = Subject::Player(Uuid::from_u128(3));
    let mut rules = Rules::default();
    rules.set("a", None, &who, Sight::Hidden);
    rules.set("a", Some(ann), &who, Sight::Shown);
    assert_eq!(rules.value(ann, &who), Sight::Shown);
    assert_eq!(rules.value(bob, &who), Sight::Hidden);
    rules.set("b", Some(ann), &who, Sight::Unlisted);
    assert_eq!(rules.value(ann, &who), Sight::Unlisted);
    rules.set("b", Some(ann), &who, Sight::Shown);
    rules.set("a", None, &who, Sight::Shown);
    assert_eq!(rules.value(bob, &who), Sight::Shown);
}

#[test]
fn a_plugin_rules_a_bounded_number() {
    let mut rules = Rules::default();
    let entity = |number| Subject::Entity {
        world: String::new(),
        number,
    };
    for n in 0..u32::try_from(MAX_SUBJECTS).unwrap_or(0) {
        assert!(rules.set("a", None, &entity(n), Sight::Hidden));
    }
    assert!(!rules.set("a", None, &entity(u32::MAX), Sight::Hidden));
    assert!(rules.set("a", None, &entity(0), Sight::Unlisted));
}

#[test]
fn a_greater_value_of_another_plugin_counts() {
    let who = Subject::Player(Uuid::from_u128(3));
    let ann = Uuid::from_u128(1);
    let mut rules = Rules::default();
    rules.set("a", None, &who, Some((1, 12)));
    rules.set("b", None, &who, Some((2, 9)));
    assert_eq!(rules.value(ann, &who), Some((2, 9)));
    rules.set("b", Some(ann), &who, None);
    assert_eq!(rules.value(ann, &who), Some((1, 12)));
}
