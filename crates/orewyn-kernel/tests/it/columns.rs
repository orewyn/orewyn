//! Column packing: what the host packs is what the guest bindings read.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;

use orewyn_contracts::Query;
use orewyn_kernel::{EntityId, Store, matching_rows, pack_column};
use orewyn_shared::guest::columns::Column;
use proptest::prelude::*;

/// One entity: which of the components `a` (4 bytes), `b` (2 bytes) and `c` (1 byte) it has.
type Spec = (Option<[u8; 4]>, Option<[u8; 2]>, Option<u8>);

fn spec() -> impl Strategy<Value = Spec> {
    (
        prop::option::of(any::<[u8; 4]>()),
        prop::option::of(any::<[u8; 2]>()),
        prop::option::of(any::<u8>()),
    )
}

fn build(specs: &[Spec]) -> Store {
    let mut store = Store::new();
    store.define("t:a", 4).unwrap();
    store.define("t:b", 2).unwrap();
    store.define("t:c", 1).unwrap();
    for (a, b, c) in specs {
        let e = store.spawn();
        if let Some(v) = a {
            store.set(e, "t:a", v).unwrap();
        }
        if let Some(v) = b {
            store.set(e, "t:b", v).unwrap();
        }
        if let Some(v) = c {
            store.set(e, "t:c", &[*v]).unwrap();
        }
    }
    store
}

proptest! {
    #[test]
    fn packing_round_trips_through_the_guest_columns(specs in prop::collection::vec(spec(), 0..60)) {
        let store = build(&specs);
        let query = Query {
            read: vec!["t:a".to_owned(), "t:b".to_owned()],
            without: vec!["t:c".to_owned()],
            ..Query::default()
        };
        let rows = matching_rows(&store, &query);
        // The same rows, found by looking at each spec in turn.
        let mut expected: BTreeMap<u64, ([u8; 4], [u8; 2])> = BTreeMap::new();
        for (i, (a, b, c)) in specs.iter().enumerate() {
            if let (Some(a), Some(b), None) = (a, b, c) {
                expected.insert(i as u64 + 1, (*a, *b));
            }
        }
        let ids: Vec<u64> = rows.iter().map(|e: &EntityId| e.0).collect();
        prop_assert_eq!(&ids, &expected.keys().copied().collect::<Vec<_>>());
        let a = pack_column(&store, "t:a", &rows);
        let b = pack_column(&store, "t:b", &rows);
        let col_a = Column::new(&a, 4);
        let col_b = Column::new(&b, 2);
        prop_assert_eq!(col_a.len(), rows.len());
        for (i, id) in ids.iter().enumerate() {
            let (ea, eb) = expected[id];
            prop_assert_eq!(col_a.row(i).unwrap(), &ea[..]);
            prop_assert_eq!(col_b.row(i).unwrap(), &eb[..]);
        }
        prop_assert_eq!(col_a.rows().count(), rows.len());
    }
}

#[test]
fn rows_arrive_in_entity_id_order_even_when_components_are_added_out_of_order() {
    let mut store = Store::new();
    store.define("t:a", 1).unwrap();
    let ids: Vec<EntityId> = (0..5).map(|_| store.spawn()).collect();
    for i in [3usize, 0, 4, 1, 2] {
        store
            .set(ids[i], "t:a", &[u8::try_from(i).unwrap()])
            .unwrap();
    }
    let query = Query {
        read: vec!["t:a".to_owned()],
        ..Query::default()
    };
    let rows = matching_rows(&store, &query);
    assert_eq!(rows, ids);
    assert_eq!(pack_column(&store, "t:a", &rows), [0, 1, 2, 3, 4]);
}
