//! Which block a neighbour update of a command names.

use super::{ABOVE, AT, set, start};
use crate::common::building::{assert_blocks, passes, state_of};
use crate::common::worlds::nothing_for;

/// As in vanilla, `setblock` names the block that it put there in its neighbour updates, and
/// its `destroy` mode also names the block that it broke. `test:crops` marks stone alone.
#[tokio::test]
async fn setblock_names_the_new_block_and_destroy_the_broken_one() {
    const BESIDE: [i32; 3] = [3, 63, 3];
    const FAR: [i32; 3] = [4, 65, 3];
    let (_dir, instance, mut ann) = start("sponge", "\"neighbour-change\"").await;
    set(&instance, AT, "sponge");
    set(&instance, BESIDE, "stone");
    passes(&mut ann, ABOVE, "iron_block").await;
    set(&instance, ABOVE, "air");
    set(&instance, BESIDE, "air");
    // The hook of that removal has run once a later command shows.
    set(&instance, FAR, "glass");
    passes(&mut ann, FAR, "glass").await;
    nothing_for(&mut ann, 500, |_| false).await;
    assert_blocks(&ann, &[(ABOVE, state_of("air"))]);
    set(&instance, BESIDE, "stone");
    passes(&mut ann, ABOVE, "iron_block").await;
    set(&instance, ABOVE, "air");
    passes(&mut ann, ABOVE, "air").await;
    set(&instance, BESIDE, "air destroy");
    passes(&mut ann, ABOVE, "iron_block").await;
    instance.shutdown().await;
}
