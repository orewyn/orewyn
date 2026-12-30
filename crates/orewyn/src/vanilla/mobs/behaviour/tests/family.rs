//! The goals between animals of one kind: a partner in love, and the parent of a baby.

use orewyn_shared::world::mobs::{MobPeer, MobSenses};

use super::{ANIMAL, Floor, Mind, MobMind, alone};

fn peer(id: u128, x: f64, baby: bool, in_love: bool) -> MobPeer {
    MobPeer {
        id,
        feet: [x, 63.0, 0.5].into(),
        baby,
        in_love,
    }
}

/// The mate that the mind names, and the blocks that it walked to, in 200 ticks in water,
/// where it does not stroll.
fn watch(baby: bool, in_love: bool, peers: &[MobPeer]) -> (Option<u128>, Vec<[i32; 3]>) {
    let mut floor = Floor {
        flooded: true,
        ..Floor::default()
    };
    let mut mind = Mind::new(ANIMAL, 7);
    let mate = (0..200).find_map(|_| {
        let senses = MobSenses {
            baby,
            in_love,
            peers,
            ..alone()
        };
        mind.tick(senses, &mut floor).mate
    });
    (mate, floor.asked)
}

#[test]
fn two_in_love_have_a_baby_once_they_are_together() {
    let (mate, _) = watch(false, true, &[peer(2, 1.5, false, true)]);
    assert_eq!(mate, Some(2));
}

#[test]
fn it_walks_to_a_partner_and_waits_to_be_near_it() {
    let (mate, asked) = watch(false, true, &[peer(2, 6.5, false, true)]);
    assert_eq!(mate, None);
    assert!(asked.contains(&[6, 63, 0]), "{asked:?}");
}

#[test]
fn it_takes_no_partner_that_is_not_in_love() {
    let (mate, asked) = watch(false, true, &[peer(2, 6.5, false, false)]);
    assert_eq!((mate, asked), (None, Vec::new()));
}

#[test]
fn a_baby_follows_a_grown_animal_and_not_another_baby() {
    let (_, asked) = watch(true, false, &[peer(2, 4.5, true, false)]);
    assert!(asked.is_empty(), "{asked:?}");
    let (_, asked) = watch(true, false, &[peer(2, 6.5, false, false)]);
    assert!(asked.contains(&[6, 63, 0]), "{asked:?}");
}
