//! The answer of one mob in its byte form.

use super::*;
use crate::world::mobs::{MobGesture, ThrowBack};

#[test]
fn an_answer_round_trips() {
    let answer = MobAnswer {
        number: 4,
        action: MobAction {
            yaw: 90.0,
            head: [1.0, 2.0].into(),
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
            teleport: Some([1.0, 2.0, 3.0].into()),
            target: MobTarget::Entity(9),
            attack: Some(MobAttack::Hit(MobHit {
                damage: 3.0,
                effects: Vec::from([StatusEffect {
                    name: String::from("poison"),
                    amplifier: 1,
                    duration: -1,
                }]),
            })),
            enter: Some([1, 2, 3].into()),
            gathered: true,
            graze: Some(Graze::Bites),
            door: Some(DoorStrike {
                at: [1, 2, 3].into(),
                ticks: 5,
            }),
            jet: Some(Jet::Push([0.1; 3].into())),
            curl: Some(Curl::Stands),
            fuse: Some(Fuse::Explodes),
            looks: MobLooks::default()
                .name("variant", "cold")
                .flag("charged", true)
                .number("level", 2),
            take: Some(3),
            throw_item: Some([4.0; 3].into()),
            consumes: true,
            keep: true,
            answer: Some(ClickAnswer::Become(String::from("minecraft:milk_bucket"))),
            becomes: Some(String::from("drowned")),
            throws: true,
            tames: true,
            attributes: Some(OWN),
            wants: Some(Vec::from([String::from("minecraft:emerald")])),
            duplicate: true,
            level_event: Some(1025),
            gesture: Some(MobGesture::Roar),
            turns_away: Some(Vec::from([String::from("arrow")])),
            aims: MobTarget::Entity(7),
            throws_back: Some(ThrowBack {
                projectiles: Vec::from([String::from("trident")]),
                sound: String::from("entity.breeze.deflect"),
            }),
            heads: [MobTarget::Entity(8), MobTarget::Nobody, MobTarget::Keep],
        },
    };
    assert_eq!(decode(&encode(&answer)), Some(answer));
}
