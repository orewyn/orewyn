//! A monster: how much faster its baby runs after a player.

use orewyn_shared::world::mobs::{MobSenses, Monster};

use super::{Floor, Mind, MobMind, alone};
use crate::vanilla::mobs::behaviour::Hunter;

const HUNTER: Hunter = Hunter {
    health: 20.0,
    damage: 3.0,
    speed: 0.2,
    baby_speed: 1.5,
    monster: Monster {
        follow_range: 35.0,
        armor: 2.0,
        experience: [5, 12],
        undead: true,
        burns: true,
        alerts: true,
    },
};

/// The speed at which it goes for a player who is 10 blocks off.
fn charges(baby: bool) -> f32 {
    let mut floor = Floor::default();
    let mut mind = Mind::hunter(HUNTER, 7);
    let senses = MobSenses {
        baby,
        target: Some([10.5, 63.0, 0.5].into()),
        ..alone()
    };
    let speed = (0..10).map(|_| mind.tick(senses, &mut floor).drive.speed);
    speed.fold(0.0, f32::max)
}

#[test]
fn a_baby_runs_half_as_fast_again() {
    let (grown, baby) = (charges(false), charges(true));

    assert!((grown - 0.2).abs() < 1e-6, "{grown}");
    assert!((baby - 0.3).abs() < 1e-6, "{baby}");
}
