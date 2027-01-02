//! A publication takes over what did not change, and hears of the players whose progress did.

use std::sync::Arc;

use super::{chunk, worlds};
use crate::kernel::store::EntityId;
use crate::model::statistics::StatType;

const JUMPS: (StatType, &str) = (StatType::Custom, "minecraft:jump");

#[test]
fn a_new_view_takes_over_a_table_that_did_not_change() {
    let worlds = worlds();
    worlds.publish_chunks("w", [chunk(1)], &[]);
    worlds.publish_view();
    let first = worlds.latest_view();
    // A table of the live worlds that is not read again: holding it would block otherwise.
    let chunks = worlds.chunks.write().unwrap();
    worlds.place(EntityId(1), "w");
    worlds.publish_view();
    drop(chunks);
    let next = worlds.latest_view();
    assert_eq!(next.view_number(), first.view_number() + 1);
    assert!(Arc::ptr_eq(&first.chunks.share(), &next.chunks.share()));
}

#[test]
fn a_read_of_progress_names_nobody_and_a_player_who_left_has_none() {
    let worlds = worlds();
    let player = EntityId(1);
    worlds.place(player, "w");
    let handle = worlds.handles().ensure(player);
    worlds.want_progress();
    worlds.publish_view();
    // The publication of the progress itself left a mark, with nothing more to publish.
    worlds.publish_view();
    let row = worlds.client_of(player).unwrap();
    assert_eq!(row.statistics.lock().get(JUMPS.0, JUMPS.1), 0);
    assert!(!worlds.mark.take(), "a read is not a change");
    row.statistics.lock().add(JUMPS.0, JUMPS.1, 1);
    worlds.publish_view();
    let view = worlds.latest_view();
    let counted = view.progress_of(handle).unwrap().statistics;
    assert_eq!(counted.get(JUMPS.0, JUMPS.1), 1);
    worlds.forget(player);
    worlds.publish_view();
    assert!(worlds.latest_view().progress_of(handle).is_none());
}
