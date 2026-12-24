//! Which flowers follow an eyeblossom that turned, and when.

use orewyn_shared::world::behaviour::{BlockBehaviour, BlockView, Pos};
use orewyn_shared::world::ticks::TickRandom;

use super::world::{Flat, Rules};

/// The flat world at night.
struct Night(Flat);

impl BlockView for Night {
    fn state(&self, pos: Pos) -> Option<u32> {
        self.0.state(pos)
    }

    fn eyeblossom_open(&self) -> Option<bool> {
        Some(true)
    }
}

#[test]
fn the_flowers_near_one_that_turns_follow_later_the_farther_they_are() {
    let rules = Rules::load();
    let near = [2, 64, 0];
    let view = Night(rules.world(&[
        ([0, 64, 0], "closed_eyeblossom"),
        (near, "closed_eyeblossom"),
        ([1, 64, 0], "open_eyeblossom"),
        ([4, 64, 0], "closed_eyeblossom"),
    ]));
    let flower = rules.state("closed_eyeblossom");
    for seed in 0..50 {
        let mut random = TickRandom::new(&[seed]);
        let turned = rules
            .blocks
            .random_tick(&view, [0, 64, 0], flower, &mut random);
        // The one 4 blocks away is too far, and the open one has nothing left to do.
        let [(at, delay, _)] = turned.ticks[..] else {
            panic!("{:?}", turned.ticks);
        };
        assert_eq!(at, near);
        assert!((10..=20).contains(&delay), "{delay}");
    }
}
