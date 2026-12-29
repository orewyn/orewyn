//! The mind of a mob whose looks the tests change. It stands, a bat in the air, and while a
//! player holds a feather it dresses as its type says. A pig asks for a variant that only wolves
//! have, and a pufferfish puffs up. A panda takes its dress off again while a player holds a bone.
//! A shulker sits on a wall and opens, and shuts for a bone.
//! A shut shulker turns arrows away until it opens. For a clock it shuts and asks to turn a cow
//! away, which is no projectile. For a stick it shuts and throws arrows back. A sniffer digs,
//! and rises for a bone. An enderman carries a block, angry, and lets go of it for a bone. In
//! love, it names another sniffer in love as its mate.

use alloc::vec::Vec;

use orewyn::chunks::mobs::{
    MobAction, MobLooks, MobMind, MobPlayer, MobSenses, MobWorld, ThrowBack,
};
use orewyn::chunks::physics::Drive;

#[derive(Debug)]
pub struct Dresser {
    looks: MobLooks,
    /// What it shows while a player holds a bone.
    undressed: MobLooks,
    drive: Drive,
    /// A shulker, which turns arrows away while it is shut.
    turns: bool,
}

impl Dresser {
    /// The mind of a mob of the type, or `None` for a type that is not dressed.
    pub fn new(kind: &str) -> Option<Self> {
        let looks = MobLooks::default();
        let drive = match kind {
            "bat" => Drive::HOVER,
            _ => Drive::default(),
        };
        let looks = match kind {
            "bat" => looks.flag("resting", true),
            "cat" => looks
                .name("variant", "siamese")
                .name("collar_color", "blue")
                .flag("tamed", true)
                .flag("sitting", true)
                .flag("lying", true)
                .flag("relaxed", true),
            "bee" => looks.flag("angry", true).flag("stung", true),
            "creaking" => looks.flag("active", true).flag("crumbling", true),
            "warden" => looks.number("anger", 80),
            "creeper" => looks.flag("charged", true),
            // A grass block without snow.
            "enderman" => looks.number("carried_block", 9).flag("angry", true),
            "evoker" => looks.name("spell", "fangs").flag("celebrating", true),
            "piglin" => looks
                .flag("dancing", true)
                .flag("charging_crossbow", true),
            "pillager" => looks
                .flag("charging_crossbow", true)
                .flag("celebrating", true),
            "vindicator" => looks.flag("aggressive", true),
            "witch" => looks.flag("drinking", true).flag("celebrating", true),
            "panda" => panda(true),
            "pig" => looks.name("variant", "ashen"),
            "pufferfish" => looks.number("puff_state", 2),
            "shulker" => looks.name("attach_face", "north").number("peek", 100),
            "sniffer" => looks.name("state", "digging"),
            _ => return None,
        };
        let undressed = match kind {
            "bee" => MobLooks::default()
                .flag("angry", false)
                .flag("stung", false),
            "cat" => MobLooks::default()
                .flag("lying", false)
                .flag("relaxed", false),
            "creaking" => MobLooks::default()
                .flag("active", false)
                .flag("crumbling", false),
            "warden" => MobLooks::default().number("anger", 0),
            "enderman" => MobLooks::default()
                .number("carried_block", 0)
                .flag("angry", false),
            "panda" => panda(false),
            "shulker" => MobLooks::default().number("peek", 0),
            "sniffer" => MobLooks::default().name("state", "rising"),
            _ => MobLooks::default(),
        };
        Some(Self {
            looks,
            undressed,
            drive,
            turns: kind == "shulker",
        })
    }
}

impl MobMind for Dresser {
    fn tick(&mut self, senses: MobSenses<'_>, _: &mut dyn MobWorld) -> MobAction {
        let holds = |item| {
            let held = |p: &MobPlayer| p.held[0].as_deref() == Some(item);
            senses.players.iter().any(held)
        };
        let mut action = MobAction::facing(senses.yaw);
        action.drive = self.drive;
        // Only the sniffer of the dressed types eats, so only it is ever in love.
        let lover = senses.peers.iter().find(|m| senses.in_love && m.in_love);
        action.mate = lover.map(|m| m.id);
        if holds("minecraft:feather") {
            action.looks = self.looks.clone();
        } else if holds("minecraft:bone") {
            action.looks = self.undressed.clone();
        }
        if self.turns {
            if holds("minecraft:feather") {
                action.turns_away = Some(Vec::new());
            } else if holds("minecraft:bone") {
                action.turns_away = Some(Vec::from(["arrow".into()]));
            } else if holds("minecraft:clock") {
                action.looks = self.undressed.clone();
                action.turns_away = Some(Vec::from(["arrow".into(), "cow".into()]));
            } else if holds("minecraft:stick") {
                action.looks = self.undressed.clone();
                action.throws_back = Some(ThrowBack {
                    projectiles: Vec::from(["arrow".into()]),
                    sound: "entity.breeze.deflect".into(),
                });
            }
        }
        action
    }
}

/// Everything that a panda does at once, on or off.
fn panda(on: bool) -> MobLooks {
    ["eating", "sneezing", "rolling", "sitting", "on_back"]
        .into_iter()
        .fold(MobLooks::default(), |looks, key| looks.flag(key, on))
}
