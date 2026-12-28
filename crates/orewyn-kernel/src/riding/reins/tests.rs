use orewyn_shared::world::mobs::Mount;

use super::{Reins, TooFar};

fn horse() -> Mount {
    Mount {
        seats: 1,
        speed: 0.2,
        jump: 0.7,
        ..Mount::default()
    }
}

#[test]
fn a_mount_runs_at_its_speed_and_no_faster() {
    let mount = horse();
    let mut reins = Reins::new(&mount, 0, 0.0);
    for tick in 1..100_u32 {
        let x = f64::from(tick) * 0.5;
        let step = [[x, 0.0, 0.0], [x + 0.5, 0.0, 0.0]];
        assert_eq!(
            reins.take(&mount, tick.into(), step, true),
            Ok(()),
            "{tick}"
        );
    }
    let mut refused = false;
    for tick in 100..120_u32 {
        let step = [[0.0; 3], [2.0, 0.0, 0.0]];
        refused |= reins.take(&mount, tick.into(), step, true) == Err(TooFar::Fast);
    }
    assert!(refused);
}

#[test]
fn a_mount_jumps_as_high_as_its_strength_and_does_not_hover_up() {
    let mount = horse();
    let mut reins = Reins::new(&mount, 0, 0.0);
    let jump = [[0.0; 3], [0.0, 3.0, 0.0]];
    assert_eq!(reins.take(&mount, 1, jump, false), Ok(()));
    let higher = [[0.0, 3.0, 0.0], [0.0, 6.0, 0.0]];
    assert_eq!(reins.take(&mount, 2, higher, false), Err(TooFar::High));
}

#[test]
fn a_mount_that_flies_climbs_at_its_speed() {
    let mount = Mount {
        flight: Some(0.05),
        ..horse()
    };
    let mut reins = Reins::new(&mount, 0, 0.0);
    for tick in 1..50_u32 {
        let y = f64::from(tick);
        let step = [[0.0, y, 0.0], [0.0, y + 1.0, 0.0]];
        assert_eq!(reins.take(&mount, tick.into(), step, false), Ok(()));
    }
}
