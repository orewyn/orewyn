use alloc::string::String;
use alloc::vec::Vec;

use super::{ListedMob, MobAnswer, MobBatch, MobSense, MobType, SpawnList, SpawnPlace};
use crate::world::db::{decode, encode};
use crate::world::mobs::{
    Curl, DoorStrike, Fuse, Graze, Jet, MobAction, MobForage, MobHive, MobPeer, MobPlayer,
    MobSurroundings, Monster,
};
use crate::world::physics::Drive;
use crate::world::spawning::Category;

#[test]
fn a_batch_round_trips() {
    let batch = MobBatch {
        players: Vec::from([MobPlayer {
            id: 3,
            feet: [1.0, 2.0, 3.0],
            eye_y: 3.6,
            held: [Some(String::from("minecraft:wheat")), None],
            frightening: true,
            harmless: false,
        }]),
        peers: Vec::from([(
            String::from("cow"),
            Vec::from([MobPeer {
                id: 9,
                feet: [0.0; 3],
                baby: true,
                in_love: false,
            }]),
        )]),
        undead: Vec::from([[1.0; 3]]),
        feared: Vec::new(),
        mobs: Vec::from([MobSense {
            number: 4,
            kind: String::from("cow"),
            seed: 7,
            id: 9,
            on_ground: true,
            breaks_doors: true,
            target: Some([5.0; 3]),
            forage: Some(MobForage {
                nectar: true,
                homeward: false,
                found: Some(MobSurroundings {
                    flower: Some([1, 2, 3]),
                    hive: Some(MobHive {
                        hive: [4, 5, 6],
                        door: [7, 8, 9],
                    }),
                }),
            }),
            ..MobSense::default()
        }]),
    };
    assert_eq!(decode(&encode(&batch)), Some(batch));
}

#[test]
fn an_answer_round_trips() {
    let answer = MobAnswer {
        number: 4,
        action: MobAction {
            yaw: 90.0,
            head: [1.0, 2.0],
            drive: Drive {
                side: 0.0,
                ahead: 1.0,
                speed: 0.2,
                jump: true,
                floats: false,
                flight: Some(0.1),
            },
            mate: Some(12),
            lays: true,
            hop: Some(0.4),
            teleport: Some([1.0, 2.0, 3.0]),
            bites: true,
            enter: Some([1, 2, 3]),
            gathered: true,
            graze: Some(Graze::Bites),
            door: Some(DoorStrike {
                at: [1, 2, 3],
                ticks: 5,
            }),
            jet: Some(Jet::Push([0.1; 3])),
            curl: Some(Curl::Stands),
            fuse: Some(Fuse::Explodes),
        },
    };
    assert_eq!(decode(&encode(&answer)), Some(answer));
}

#[test]
fn a_type_round_trips() {
    let kind = MobType {
        kind: String::from("zombie"),
        health: Some((20.0, 20.0)),
        monster: Some(Monster {
            follow_range: 35.0,
            armor: 2.0,
            experience: [5, 12],
            undead: true,
            burns: true,
            alerts: true,
        }),
        leashes: true,
        ..MobType::default()
    };
    assert_eq!(decode(&encode(&kind)), Some(kind));
}

#[test]
fn spawn_lists_round_trip() {
    let list = |place, category| SpawnList {
        place,
        category,
        mobs: Vec::from([ListedMob {
            kind: String::from("cow"),
            weight: 8,
            group: (2, 4),
        }]),
    };
    let structure = SpawnPlace::Structure {
        id: String::from("minecraft:swamp_hut"),
        within_pieces: true,
    };
    let lists = Vec::from([
        list(
            SpawnPlace::Biome(String::from("#minecraft:is_forest")),
            Category::Creature,
        ),
        list(structure, Category::WaterAmbient),
    ]);
    assert_eq!(decode::<Vec<SpawnList>>(&encode(&lists)), Some(lists));
}
