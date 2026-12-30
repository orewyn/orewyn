//! Which shots are valid.

use alloc::vec::Vec;

use crate::world::mobs::{MAX_SHOT_SPEED, MobProjectile, MobShot};

#[test]
fn a_shot_that_no_mob_has_is_not_valid() {
    let shot = MobShot {
        projectile: MobProjectile::Arrow,
        at: [0.0; 3].into(),
        speed: 1.6,
        spread: 0.0,
        damage: 0.0,
        effects: Vec::new(),
    };
    assert!(shot.is_valid());
    for speed in [f32::NAN, 0.0, MAX_SHOT_SPEED + 1.0] {
        assert!(
            !MobShot {
                speed,
                ..shot.clone()
            }
            .is_valid(),
            "{speed}"
        );
    }
    assert!(
        !MobShot {
            spread: -1.0,
            ..shot.clone()
        }
        .is_valid()
    );
    assert!(
        !MobShot {
            damage: f32::NAN,
            ..shot.clone()
        }
        .is_valid()
    );
    assert!(
        !MobShot {
            at: [f64::INFINITY; 3].into(),
            ..shot
        }
        .is_valid()
    );
}
