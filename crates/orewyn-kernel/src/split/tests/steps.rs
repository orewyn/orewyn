//! The tables that the steps of a world write, which are not keyed by player or world alone.

use orewyn_contracts::contracts::Handle;

use super::{IN_A, IN_B, NOWHERE, part};
use crate::kernel::plugin_input::WorldEvent;
use crate::kernel::reads::Spawned;
use crate::kernel::split::Split;
use crate::kernel::store::{EntityId, Staged, Store};
use crate::kernel::vibrations::Vibrations;

#[test]
fn vibrations_split_by_the_world_of_the_listener_and_the_walker() {
    // Listener 3 moved to `b` while a vibration of `a` travels to it.
    let listeners = [(1, "a", "a"), (2, "b", "b"), (3, "b", "a")];
    let mut whole = Vibrations::sample(&listeners, &[IN_A, IN_B, NOWHERE]);
    let before = format!("{whole:?}");
    let a = whole.split(&part("a", 0));
    let b = whole.split(&part("b", 1));
    assert_eq!(a.contents(), (vec![1], vec![1], vec![IN_A]));
    assert_eq!(b.contents(), (vec![2, 3], vec![2, 3], vec![IN_B]));
    whole.join(a);
    whole.join(b);
    assert_eq!(format!("{whole:?}"), before);
}

#[test]
fn rewards_come_back_in_the_order_of_the_worlds() {
    let mut rewards = vec![(IN_B, "b"), (IN_A, "x"), (IN_B, "c"), (IN_A, "y")];
    let a = rewards.split(&part("a", 0));
    let b = rewards.split(&part("b", 1));
    rewards.join(a);
    rewards.join(b);
    assert_eq!(
        rewards,
        [(IN_A, "x"), (IN_A, "y"), (IN_B, "b"), (IN_B, "c")]
    );
}

fn event(world: &str, other: &str) -> WorldEvent {
    WorldEvent {
        event: "orewyn:world/player-left",
        player: Handle {
            slot: 0,
            generation: 0,
        },
        world: world.to_owned(),
        other: other.to_owned(),
        entity: None,
        chunk: None,
    }
}

#[test]
fn world_events_come_back_in_the_order_of_the_worlds() {
    let mut events = vec![event("b", "1"), event("a", "2"), event("a", "3")];
    let a = events.split(&part("a", 0));
    let b = events.split(&part("b", 1));
    assert!(events.is_empty());
    events.join(a);
    events.join(b);
    let want = [event("a", "2"), event("a", "3"), event("b", "1")];
    assert_eq!(events, want);
}

#[test]
fn the_names_that_wait_split_by_the_world_of_the_entity() {
    let [one, two, three] = [EntityId(11), EntityId(12), EntityId(13)];
    let mut names = vec![
        Spawned::sample(one, "b"),
        Spawned::sample(two, "a"),
        Spawned::sample(three, "b"),
    ];
    let a = names.split(&part("a", 0));
    let b = names.split(&part("b", 1));
    names.join(a);
    names.join(b);
    let ids: Vec<EntityId> = names.iter().map(Spawned::id).collect();
    assert_eq!(ids, [two, one, three]);
}

/// A step of the worlds `a` and `b` whose stocks are filled.
fn step() -> (Store, Staged) {
    let (mut store, mut staged) = (Store::new(), Staged::default());
    let worlds = ["a".to_owned(), "b".to_owned()];
    staged.fill(&mut store, worlds.iter());
    staged.begin(&store);
    (store, staged)
}

/// More than a world has in its stock, so that it numbers past it too.
const MANY: usize = 40;

fn spawn(staged: &mut Staged, store: &mut Store, world: &str) -> Vec<EntityId> {
    (0..MANY).map(|_| staged.spawn(store, world)).collect()
}

#[test]
fn a_part_numbers_what_it_spawns_as_the_whole_does() {
    let (mut store, mut whole) = step();
    let want = ["a", "b"].map(|w| spawn(&mut whole, &mut store, w));
    let more = ["a", "b"].map(|w| spawn(&mut whole, &mut store, w));

    let (mut store, mut staged) = step();
    let mut a = staged.split(&part("a", 0));
    let mut b = staged.split(&part("b", 1));
    // The second world first: what one takes does not change what the other gets.
    let got_b = spawn(&mut b, &mut store, "b");
    let got_a = spawn(&mut a, &mut store, "a");
    assert_eq!([got_a, got_b], want);
    staged.join(a);
    staged.join(b);
    // The whole goes on where the parts stopped.
    let on = ["a", "b"].map(|w| spawn(&mut staged, &mut store, w));
    assert_eq!(on, more);
    staged.apply(&mut store, &crate::kernel::handles::SharedHandles::new());
    assert_eq!(store.entities().len(), 4 * MANY);
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "a step of a world issued a handle")]
fn a_debug_build_stops_at_a_handle_that_a_step_issues() {
    let handles = crate::kernel::handles::SharedHandles::new();
    crate::kernel::handles::sealed(true, || handles.ensure(IN_A));
}

#[test]
fn a_step_looks_up_a_handle_that_was_issued_before() {
    let handles = crate::kernel::handles::SharedHandles::new();
    let issued = handles.ensure(IN_A);
    let found = crate::kernel::handles::sealed(true, || handles.ensure(IN_A));
    assert_eq!(found, issued);
}
