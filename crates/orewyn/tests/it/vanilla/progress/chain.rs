//! A player earns a chain of vanilla advancements and hears about it.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test"
)]

use crate::vanilla::progress::common;

use common::{at, id};
use orewyn::vanilla::progress::predicate::NoExternal;
use orewyn::vanilla::progress::{
    AdvIdx, Catalogue, Fact, Outcome, Progress, Trigger, TriggerEvent,
};

fn pickup(c: &Catalogue, p: &mut Progress, item: &str) -> Outcome {
    let stack = Fact::item(id(item), 1);
    let event = TriggerEvent::new(Trigger::InventoryChanged)
        .with("changed", stack.clone())
        .with("items", Fact::List(vec![stack]))
        .with(
            "slots",
            Fact::record([
                ("occupied", Fact::Number(1.0)),
                ("full", Fact::Number(0.0)),
                ("empty", Fact::Number(35.0)),
            ]),
        );
    p.handle(c, &event, at(1), &NoExternal)
}

fn adv(c: &Catalogue, name: &str) -> AdvIdx {
    c.find(&id(name)).unwrap()
}

#[test]
fn a_story_chain_is_earned_and_sent() {
    let Some(c) = common::vanilla() else {
        return;
    };
    let mut p = Progress::new(&c);
    let first = p.take_update(&c).unwrap();
    assert!(first.reset && first.added.is_empty());
    assert_eq!(p.take_update(&c), None);

    let root = adv(&c, "story/root");
    let stone = adv(&c, "story/mine_stone");
    let tool = adv(&c, "story/upgrade_tools");
    let done = pickup(&c, &mut p, "crafting_table");
    assert!(done.completed.contains(&root), "{done:?}");

    // The root shows with what lies up to two steps beyond it.
    let update = p.take_update(&c).unwrap();
    assert!(!update.reset);
    assert!([root, stone, tool].iter().all(|a| update.added.contains(a)));
    assert!(!update.added.contains(&adv(&c, "story/smelt_iron")));
    assert!(update.progress.iter().any(|e| e.advancement == stone));
    assert!(
        update
            .progress
            .iter()
            .all(|e| update.added.contains(&e.advancement))
    );

    assert!(pickup(&c, &mut p, "cobblestone").completed.contains(&stone));
    let update = p.take_update(&c).unwrap();
    assert!(update.added.contains(&adv(&c, "story/smelt_iron")));
    assert!(!update.added.contains(&adv(&c, "story/iron_tools")));
    assert!(
        update
            .progress
            .iter()
            .any(|e| e.advancement == stone && e.criteria.iter().all(|(_, t)| *t == Some(at(1))))
    );
    assert!(
        pickup(&c, &mut p, "stone_pickaxe")
            .completed
            .contains(&tool)
    );

    // A finished advancement does not listen any more.
    assert_eq!(pickup(&c, &mut p, "stone_pickaxe"), Outcome::default());

    assert!(p.revoke_all(&c, root));
    assert!(p.revoke_all(&c, stone));
    assert!(p.revoke_all(&c, tool));
    let update = p.take_update(&c).unwrap();
    assert!(update.removed.contains(&root) && update.removed.contains(&stone));
    assert!(
        pickup(&c, &mut p, "crafting_table")
            .completed
            .contains(&root)
    );
}

#[test]
fn a_tick_completes_a_recipe_advancement_once() {
    let Some(c) = common::vanilla() else {
        return;
    };
    let mut p = Progress::new(&c);
    p.take_update(&c);
    let table = adv(&c, "recipes/decorations/crafting_table");
    let waiting = p.listening(Trigger::Tick);
    let tick = TriggerEvent::new(Trigger::Tick);
    let outcome = p.handle(&c, &tick, at(0), &NoExternal);
    assert!(outcome.completed.contains(&table));
    let rewards = &c.advancement(table).unwrap().rewards;
    assert_eq!(rewards.recipes, [id("crafting_table")]);
    assert_eq!(p.listening(Trigger::Tick), waiting - 1);
    assert_eq!(p.listening(Trigger::Tick), 0);
    assert_eq!(p.handle(&c, &tick, at(1), &NoExternal), Outcome::default());
    // Recipe advancements have no display, so the client hears nothing.
    assert_eq!(p.take_update(&c), None);
}

#[test]
fn an_unknown_fact_is_undecided_and_never_granted() {
    let Some(c) = common::vanilla() else {
        return;
    };
    let mut p = Progress::new(&c);
    let nether = adv(&c, "story/enter_the_nether");
    let bare = TriggerEvent::new(Trigger::ChangedDimension);
    let outcome = p.handle(&c, &bare, at(0), &NoExternal);
    assert!(outcome.granted.is_empty() && !outcome.undecided.is_empty());
    let to = |d: &str| TriggerEvent::new(Trigger::ChangedDimension).with("to", Fact::Id(id(d)));
    let other = p.handle(&c, &to("overworld"), at(0), &NoExternal);
    assert!(other.granted.is_empty() && other.undecided.is_empty());
    let outcome = p.handle(&c, &to("the_nether"), at(0), &NoExternal);
    assert!(outcome.completed.contains(&nether));
}
