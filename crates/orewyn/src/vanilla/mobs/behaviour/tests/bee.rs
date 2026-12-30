//! A bee whose path ends short of its flower or of the door of its hive.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::mobs::{
    MobForage, MobHive, MobMind, MobSenses, MobSurroundings, MobWorld,
};
use orewyn_shared::world::paths::{FoundPath, PathQuery};

use super::{Mind, alone};
use crate::vanilla::mobs::bee::BEE;

/// Air, where every path ends a block above its target.
struct Short;

impl MobWorld for Short {
    fn find_path(&mut self, query: &PathQuery) -> Option<FoundPath> {
        let [x, y, z] = query.targets[0].into();
        let end = [x, y + 1, z].into();
        Some(FoundPath {
            nodes: vec![end],
            target: end,
            reached: true,
            distance: 1.0,
            climb_to: None,
        })
    }

    fn solid(&self, _: BlockPos) -> bool {
        false
    }

    fn water(&self, _: BlockPos) -> bool {
        false
    }

    fn grazeable(&self, _: BlockPos) -> bool {
        false
    }

    fn wooden_door(&self, _: BlockPos) -> bool {
        false
    }
}

/// Whether a bee at `feet` that senses `forage` comes to fly down.
fn flies_down(feet: [f64; 3], forage: MobForage) -> bool {
    let mut mind = Mind::new(BEE, 7);
    (0..40).any(|_| {
        let senses = MobSenses {
            feet: feet.into(),
            on_ground: false,
            forage: Some(forage),
            ..alone()
        };
        mind.tick(senses, &mut Short)
            .drive
            .flight
            .is_some_and(|up| up < 0.0)
    })
}

#[test]
fn a_bee_flies_the_last_bit_down_to_its_flower() {
    let forage = MobForage {
        found: Some(MobSurroundings {
            flower: Some([4, 63, 4].into()),
            hive: None,
        }),
        ..MobForage::default()
    };
    assert!(flies_down([4.18, 64.58, 4.63], forage));
}

#[test]
fn a_bee_flies_the_last_bit_down_to_the_door_of_its_hive() {
    let forage = MobForage {
        nectar: true,
        found: Some(MobSurroundings {
            flower: None,
            hive: Some(MobHive {
                hive: [4, 64, -2].into(),
                door: [4, 64, -1].into(),
            }),
        }),
        ..MobForage::default()
    };
    assert!(flies_down([4.8, 65.5, -0.1], forage));
}
