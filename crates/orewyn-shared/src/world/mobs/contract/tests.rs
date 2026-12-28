use alloc::string::String;
use alloc::vec::Vec;

use super::{ListedMob, MobAnswer, MobBatch, MobSense, MobType, SpawnList, SpawnPlace};
use crate::world::StatusEffect;
use crate::world::db::{decode, encode};
use crate::world::mobs::{
    ClickAnswer, GearSlot, MobAttributes, MobClick, MobItem, MobRules, MobStack, SpawnGear,
};
use crate::world::mobs::{
    Curl, DoorStrike, Fuse, Graze, Jet, MAX_SHOT_SPEED, MobAction, MobAttack, MobForage, MobHit,
    MobHive, MobLooks, MobNear, MobPeer, MobPlayer, MobProjectile, MobShot, MobSurroundings,
    MobTarget, Monster, Mount,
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
            near: Vec::from([MobNear {
                id: 5,
                kind: String::from("cow"),
                feet: [1.0; 3],
                in_love: true,
            }]),
            hurt_by: Some(6),
            items: Vec::from([MobItem {
                id: 3,
                feet: [2.0; 3],
                item: String::from("minecraft:emerald"),
                count: 4,
            }]),
            held: Some(MobStack {
                item: String::from("minecraft:stick"),
                count: 1,
            }),
            clicked: Some(MobClick {
                player: 8,
                item: String::from("minecraft:carrot"),
            }),
            riders: Vec::from([11, 12]),
            tamed: true,
            attributes: Some(MobAttributes {
                speed: 0.25,
                jump: 0.5,
                health: 20.0,
                strength: 3,
            }),
            parents: Some([MobAttributes::default(); 2]),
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
            baby: Some(String::from("mule")),
            lays: true,
            hop: Some(0.4),
            teleport: Some([1.0, 2.0, 3.0]),
            target: MobTarget::Entity(9),
            attack: Some(MobAttack::Hit(MobHit {
                damage: 3.0,
                effects: Vec::from([StatusEffect {
                    name: String::from("poison"),
                    amplifier: 1,
                    duration: -1,
                }]),
            })),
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
            looks: MobLooks::default()
                .name("variant", "cold")
                .flag("charged", true)
                .number("level", 2),
            take: Some(3),
            throw_item: Some([4.0; 3]),
            answer: Some(ClickAnswer::Become(String::from("minecraft:milk_bucket"))),
            throws: true,
            tames: true,
            attributes: Some(MobAttributes {
                speed: 0.25,
                jump: 0.5,
                health: 20.0,
                strength: 3,
            }),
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
        wants: Vec::from([String::from("minecraft:emerald")]),
        clicks: Vec::from([String::from("minecraft:carrot")]),
        rules: MobRules {
            gear: Vec::from([SpawnGear {
                slot: GearSlot::Head,
                item: String::from("minecraft:iron_helmet"),
                one_in: 2,
            }]),
            ..MobRules::default()
        },
        mount: Some(Mount {
            breaks_in: true,
            seats: 2,
            saddle: Some(String::from("minecraft:saddle")),
            steer: None,
            speed: 0.2,
            jump: 0.7,
            flight: Some(0.05),
            wears: Vec::from([String::from("minecraft:iron_horse_armor")]),
            chest: 5,
        }),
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

#[test]
fn each_attack_and_target_round_trips() {
    let shot = MobShot {
        projectile: MobProjectile::SmallFireball,
        at: [1.0, 2.0, 3.0],
        speed: 1.6,
        spread: 6.0,
    };
    for attack in [MobAttack::Bite, MobAttack::Shoot(shot)] {
        assert_eq!(decode(&encode(&attack)), Some(attack));
    }
    for target in [MobTarget::Keep, MobTarget::Nobody, MobTarget::Entity(7)] {
        assert_eq!(decode(&encode(&target)), Some(target));
    }
}

#[test]
fn a_shot_that_no_mob_has_is_not_valid() {
    let shot = MobShot {
        projectile: MobProjectile::Arrow,
        at: [0.0; 3],
        speed: 1.6,
        spread: 0.0,
    };
    assert!(shot.is_valid());
    for speed in [f32::NAN, 0.0, MAX_SHOT_SPEED + 1.0] {
        assert!(!MobShot { speed, ..shot }.is_valid(), "{speed}");
    }
    let spread = -1.0;
    assert!(!MobShot { spread, ..shot }.is_valid());
    let at = [f64::INFINITY; 3];
    assert!(!MobShot { at, ..shot }.is_valid());
}
