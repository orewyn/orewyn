use std::collections::BTreeMap;

use crate::kernel::handles::SharedHandles;
use crate::kernel::plugin::WriteColumn;
use crate::kernel::query::QueryState;
use crate::kernel::store::Store;
use orewyn_contracts::{PluginId, Query};

#[test]
fn writes_go_to_the_rows_of_the_view_and_skip_those_that_are_gone() {
    let (mut store, handles) = (Store::new(), SharedHandles::new());
    store.define("t:a", 1).unwrap();
    let ids: Vec<_> = (0..3).map(|_| store.spawn()).collect();
    for &e in &ids {
        store.set(e, "t:a", &[0]).unwrap();
    }
    let query = Query {
        read: vec!["t:a".to_owned()],
        write: vec!["t:a".to_owned()],
        ..Query::default()
    };
    let mut state = QueryState::default();
    state.compile(&BTreeMap::from([("q".to_owned(), query)]), &mut store);
    let view = store.publish(&handles);
    // The tick changes the store while the call runs: one row goes and one comes.
    store.despawn(ids[1]);
    let new = store.spawn();
    store.set(new, "t:a", &[9]).unwrap();
    let input = state.pack(&view, &handles);
    assert_eq!(input[0].rows, 3);
    let write = WriteColumn {
        query: "q".to_owned(),
        component: "t:a".to_owned(),
        data: vec![1, 2, 3],
    };
    let plugin = "t:p".parse::<PluginId>().unwrap();
    let checked = super::check(&plugin, &store, &state, vec![write]);
    super::apply(&mut store, &[checked]);
    assert_eq!(store.get(ids[0], "t:a"), Some(&[1][..]));
    assert_eq!(store.get(ids[1], "t:a"), None);
    assert_eq!(store.get(ids[2], "t:a"), Some(&[3][..]));
    assert_eq!(store.get(new, "t:a"), Some(&[9][..]));
}
