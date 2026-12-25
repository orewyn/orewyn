//! An armadillo's shell: what rolls it up, when it unrolls, and what it does meanwhile.

use orewyn_shared::world::mobs::{Curl, MobAction, MobPlayer, MobSenses};

use super::{ANIMAL, Animal, Floor, Mind, MobMind, alone};

const ARMADILLO: Animal = Animal {
    curls: true,
    lays: true,
    ..ANIMAL
};

/// The steps of the shell in `ticks` ticks of the senses that `at` gives for each.
fn steps<'a>(
    mind: &mut Mind,
    floor: &mut Floor,
    ticks: u32,
    at: impl Fn(u32) -> MobSenses<'a>,
) -> Vec<(u32, Curl)> {
    (0..ticks)
        .filter_map(|t| Some((t, mind.tick(at(t), floor).curl?)))
        .collect()
}

fn runner(x: f64, frightening: bool) -> [MobPlayer; 1] {
    [MobPlayer {
        id: 1,
        feet: [x, 63.0, 0.5],
        eye_y: 64.62,
        held: [None, None],
        frightening,
        harmless: false,
    }]
}

#[test]
fn it_rolls_up_near_a_sprinting_player_and_unrolls_when_that_one_is_gone() {
    let players = runner(5.5, true);
    let mut mind = Mind::new(ARMADILLO, 7);
    let mut floor = Floor::default();

    let steps = steps(&mut mind, &mut floor, 200, |t| {
        let players: &[MobPlayer] = if t < 20 { &players } else { &[] };
        MobSenses { players, ..alone() }
    });

    // Seen last in tick 19, remembered for 80, and the last 30 of them to unroll.
    let want = [
        (0, Curl::Rolls),
        (11, Curl::Hides),
        (70, Curl::Unrolls),
        (99, Curl::Stands),
    ];
    assert_eq!(steps, want);
}

#[test]
fn a_walking_player_and_a_runner_far_off_leave_it_open() {
    for players in [runner(3.5, false), runner(20.5, true)] {
        let mut mind = Mind::new(ARMADILLO, 7);
        let steps = steps(&mut mind, &mut Floor::default(), 100, |_| MobSenses {
            players: &players,
            ..alone()
        });
        assert_eq!(steps, []);
    }
}

#[test]
fn an_undead_mob_and_a_hit_roll_it_up_and_water_and_a_lead_open_it() {
    let undead = [[3.5, 63.0, 0.5]];
    let near = MobSenses {
        undead: &undead,
        ..alone()
    };
    let hit = MobSenses {
        attacked: true,
        ..alone()
    };
    for senses in [near, hit] {
        let mut mind = Mind::new(ARMADILLO, 7);
        let mut ground = Floor::default();
        assert_eq!(mind.tick(senses, &mut ground).curl, Some(Curl::Rolls));
        let held = MobSenses {
            leash: Some([0.5, 63.0, 0.5]),
            ..senses
        };
        assert_eq!(mind.tick(held, &mut ground).curl, Some(Curl::Stands));
    }
    let mut wet = Floor {
        flooded: true,
        ..Floor::default()
    };
    let mut mind = Mind::new(ARMADILLO, 7);
    assert_eq!(mind.tick(hit, &mut wet).curl, None);
}

#[test]
fn a_rolled_up_one_stays_put_and_peeks_but_still_sheds() {
    let players = runner(3.5, true);
    let mut mind = Mind::new(ARMADILLO, 7);
    let mut floor = Floor::default();
    let actions: Vec<MobAction> = (0..40_000)
        .map(|_| {
            let senses = MobSenses {
                players: &players,
                ..alone()
            };
            mind.tick(senses, &mut floor)
        })
        .collect();

    assert!(actions.iter().all(|a| a.drive.ahead == 0.0));
    assert!(actions.iter().any(|a| a.curl == Some(Curl::Peeks)));
    assert!(actions.iter().filter(|a| a.lays).count() >= 3);
}

#[test]
fn one_that_was_loaded_rolled_up_stands() {
    let mut mind = Mind::new(ARMADILLO, 7);
    let senses = MobSenses {
        curled: true,
        ..alone()
    };

    let action = mind.tick(senses, &mut Floor::default());

    assert_eq!(action.curl, Some(Curl::Stands));
}
