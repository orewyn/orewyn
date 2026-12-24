//! The partition of rows: across the copies of a plugin the rows are the
//! rows of the instance, and no row is in two copies.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;

use orewyn::kernel::{EntityId, QueryState, SharedHandles, Store, matching_rows};
use orewyn::plugin::Query;
use proptest::prelude::*;

proptest! {
    #[test]
    fn world_copies_partition_the_rows_of_the_instance(worlds in proptest::collection::vec(0usize..4, 0..40)) {
        let mut store = Store::new();
        store.define("host:player/profile", 4).unwrap();
        let mut of: BTreeMap<EntityId, usize> = BTreeMap::new();
        for w in &worlds {
            let e = store.spawn();
            store.set(e, "host:player/profile", &[1, 2, 3, 4]).unwrap();
            of.insert(e, *w);
        }
        let q = Query { read: vec!["host:player/profile".to_owned()], ..Query::default() };
        let queries = BTreeMap::from([("players".to_owned(), q.clone())]);
        let handles = SharedHandles::new();
        let all = matching_rows(&store, &q);
        let mut union: Vec<EntityId> = Vec::new();
        for world in 0..4usize {
            let mut state = QueryState::default();
            let visible = |e: EntityId| of.get(&e) == Some(&world);
            let packed = state.pack(&store, &handles, &queries, &visible);
            let rows = state.rows("players").to_vec();
            prop_assert_eq!(packed[0].rows as usize, rows.len());
            prop_assert!(rows.windows(2).all(|w| w[0] < w[1]), "entity-ID order");
            union.extend(rows);
        }
        union.sort();
        prop_assert_eq!(union, all, "the union is the instance rows, with no row twice");
    }
}
