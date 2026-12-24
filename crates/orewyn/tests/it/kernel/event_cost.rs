//! Guard rails for the cost of an event
//! ([ADR 0216](../../../../docs/adr/0216-events-under-load.md)): an event moves
//! as one pointer, and the inspector's records keep their names when they
//! hold numbers.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::kernel::events::inspector::{Inspector, InspectorSettings};
use orewyn::kernel::events::state::{Core, Event, Raised};
use orewyn::kernel::events::wire::Body;

fn core(id: u64, event: &str, world: &str) -> Core {
    Core {
        id,
        event: event.to_owned(),
        world: world.to_owned(),
        region: None,
        parent: None,
        depth: 1,
        chain: Vec::new(),
        body: Body::Custom(Vec::new()),
        reply: None,
        refused: None,
    }
}

#[test]
fn an_event_moves_as_one_pointer() {
    assert_eq!(size_of::<Event<Raised>>(), size_of::<usize>());
}

/// More names than the inspector remembers as recent, used in turns, so that
/// every lookup path runs: a recent name, a known one, a new one.
#[test]
fn records_keep_their_names_in_any_order_of_use() {
    let insp = Inspector::new(&InspectorSettings::default());
    let mut expected = Vec::new();
    for round in 0..3_u64 {
        for n in 0..9_u64 {
            let (event, world) = (format!("t:p/e{n}"), format!("t:w{}", (n + round) % 5));
            let id = round * 9 + n;
            let e = Event::raise(core(id, &event, &world), &insp, round);
            let _ = e.cut(&insp, round);
            expected.push((id, event.clone(), world.clone(), "raised"));
            expected.push((id, event, world, "done"));
        }
    }
    let got: Vec<_> = insp
        .records()
        .iter()
        .map(|r| {
            (
                r["event"].as_u64().unwrap(),
                r["type"].as_str().unwrap().to_owned(),
                r["world"].as_str().unwrap().to_owned(),
                r["state"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let expected: Vec<_> = expected
        .into_iter()
        .map(|(id, e, w, s)| (id, e, w, s.to_owned()))
        .collect();
    assert_eq!(got, expected);
}
