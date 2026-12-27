use std::sync::Arc;

use crate::kernel::handles::SharedHandles;
use crate::kernel::store::{ComponentView, Store};

fn address(view: &ComponentView, number: usize) -> *const u8 {
    view.column(number).unwrap().data().as_ptr()
}

#[test]
fn a_change_after_a_publication_copies_one_array() {
    let (mut store, handles) = (Store::new(), SharedHandles::new());
    store.define("t:a", 1).unwrap();
    store.define("t:b", 1).unwrap();
    let e = store.spawn();
    store.set(e, "t:a", &[1]).unwrap();
    store.set(e, "t:b", &[1]).unwrap();
    let first = store.publish(&handles);
    store.set(e, "t:a", &[1]).unwrap();
    assert!(
        first.same(&store.publish(&handles)),
        "the same row copies nothing"
    );
    store.set(e, "t:a", &[2]).unwrap();
    let second = store.publish(&handles);
    assert_ne!(address(&first, 0), address(&second, 0));
    assert_eq!(address(&first, 1), address(&second, 1));
    assert!(Arc::ptr_eq(&first.live, &second.live));
    assert_eq!(first.column(0).unwrap().data(), [1]);
    assert_eq!(second.column(0).unwrap().data(), [2]);
}

#[test]
fn an_entity_that_left_after_a_publication_stays_in_the_view_and_gets_no_new_handle() {
    let (mut store, handles) = (Store::new(), SharedHandles::new());
    store.define("t:a", 1).unwrap();
    let e = store.spawn();
    store.set(e, "t:a", &[1]).unwrap();
    let view = store.publish(&handles);
    let issued = handles.of(e);
    assert_eq!(handles.resolve(issued), Some(e));
    handles.release(e);
    store.despawn(e);
    assert_eq!(view.entities(), [e]);
    assert_eq!(view.column(0).unwrap().ids(), [e]);
    assert_eq!(handles.resolve(handles.of(e)), None);
}
