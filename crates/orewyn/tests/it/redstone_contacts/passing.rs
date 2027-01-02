//! What crosses a block within one tick still reaches it, as in vanilla (issue #3716).

use super::becomes;
use crate::common::building::{joined, state_of, world};
use crate::common::scene::{self, start};
use crate::common::worlds::stays;

#[tokio::test]
async fn a_move_over_a_wire_trips_it_and_one_over_a_plate_does_not_press_it() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::block(&instance, [3, 63, 2], "tripwire");
    scene::block(&instance, [3, 63, 4], "oak_pressure_plate");
    becomes(&mut ann, [3, 63, 4], "oak_pressure_plate").await;

    // One move each, from before the block to past it.
    ann.move_to(1.5, 63.0, 4.5).await.unwrap();
    ann.move_to(5.5, 63.0, 4.5).await.unwrap();
    let unpressed = state_of("oak_pressure_plate");
    stays(&mut ann, 500, |ann| ann.block_at(3, 63, 4) == unpressed).await;
    ann.move_to(1.5, 63.0, 2.5).await.unwrap();
    ann.move_to(5.5, 63.0, 2.5).await.unwrap();
    becomes(&mut ann, [3, 63, 2], "tripwire[powered=true]").await;
    instance.shutdown().await;
}
