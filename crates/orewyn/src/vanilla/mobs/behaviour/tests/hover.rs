//! Where a mob that flies heads.

use super::super::hover::spot;
use super::Floor;

#[test]
fn a_flier_heads_for_the_air_above_the_floor() {
    // The floor's top is at 63. Its lowest way ends a block above that, as vanilla's does.
    let heights = [1, 2, 3].map(|height| spot(&Floor::default(), &[([3, 63, 0], height)]));
    assert_eq!(heights, [64, 65, 66].map(|y| Some([3, y, 0])));
}
