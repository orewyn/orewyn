//! The hooks of a claimed block that a command sets run before its next set, as vanilla runs
//! a block's placement reaction inside the call that sets it.

use crate::common::building::{joined, passes, start_plugins, state_of, world};
use crate::common::scene;
use crate::common::worlds::stays;

use super::{ABOVE, AT, claiming};

#[tokio::test]
async fn a_claimed_block_hears_of_its_placing_before_the_next_set() {
    let dir = claiming("sponge", "\"placing\"");
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    // The claimed block, and then stone where its hook marks.
    let sets = [(AT, "minecraft:sponge"), (ABOVE, "minecraft:stone")];
    scene::blocks(&instance, sets);
    passes(&mut ann, ABOVE, "stone").await;
    // The hook's mark came before the stone, which therefore stays.
    let stone = state_of("stone");
    let [x, y, z] = ABOVE;
    stays(&mut ann, 500, |ann| ann.block_at(x, y, z) == stone).await;
    instance.shutdown().await;
}
