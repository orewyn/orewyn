//! A mob beside a player who holds a tool, and what a use of it shows.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Screen, Seen, TestClient};

use super::building::{joined, start, world};
use super::worlds::{entity_kind, others_until, seen};

pub struct Farm {
    pub instance: Instance,
    /// Holds the tool.
    pub ann: TestClient,
    /// Sees the entities.
    bob: TestClient,
    /// Hears the sounds.
    cal: TestClient,
    /// The mob beside Ann.
    pub mob: i32,
}

/// What a use did: what was seen of entities, the sounds that others and the player heard,
/// and the player's inventory.
#[derive(Debug)]
pub struct Used {
    pub got: Vec<Other>,
    pub heard: Vec<String>,
    pub own: Vec<String>,
    pub screen: Option<Screen>,
    /// The chat lines that the player was sent.
    pub told: Vec<String>,
}

fn sounds(seen: &[Seen]) -> Vec<String> {
    let names = seen.iter().filter_map(|s| match s {
        Seen::PlayedSound { name, category, .. } => Some(format!("{category} {name}")),
        _ => None,
    });
    names.collect()
}

/// A mob of `kind` in a pen two blocks from Ann, who holds `tool` in a world of `mode`.
pub async fn farm(kind: &str, tool: &str, mode: &str) -> Farm {
    // One goat in fifty screams on its own, which a test must not leave to chance.
    // A sheep summoned without data has a random colour.
    let data = match kind {
        "goat" => "{IsScreamingGoat:0b}",
        "sheep" => "{}",
        _ => "",
    };
    farm_with(kind, data, tool, mode).await
}

/// [`farm`] with a mob summoned with `data`.
pub async fn farm_with(kind: &str, data: &str, tool: &str, mode: &str) -> Farm {
    // Boxed: the setup of three players is a large future.
    Box::pin(farm_in(kind, data, tool, &world(mode, 0.5, None))).await
}

/// [`farm`] with the world of `config`.
async fn farm_in(kind: &str, data: &str, tool: &str, config: &str) -> Farm {
    let instance = start(config, "stone").await;
    Box::pin(farm_on(instance, kind, data, tool)).await
}

/// [`farm`] on a running instance.
pub async fn farm_on(instance: Instance, kind: &str, data: &str, tool: &str) -> Farm {
    let ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let cal = joined(&instance, "Cal").await;
    instance.command(&format!("give Ann {tool}"));
    // Fences keep a mob that acts within reach.
    for (x, z) in [(1, 0), (3, 0), (2, -1), (2, 1)] {
        instance.command(&format!("setblock {x} 63 {z} oak_fence"));
    }
    instance.command(&format!("summon {kind} 2.5 63 0.5 {data}"));
    let wanted = entity_kind(kind);
    let of = |o: &Other| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    };
    let got = others_until(&mut bob, |got| got.iter().any(|o| of(o).is_some())).await;
    let mob = got.iter().find_map(of).unwrap();
    let mut farm = Farm {
        instance,
        ann,
        bob,
        cal,
        mob,
    };
    // What the setup showed is not what a use does.
    farm.ann.seen_for(Duration::from_millis(500)).await.unwrap();
    seen(&mut farm.cal, 100).await;
    farm
}

impl Farm {
    pub async fn click(&mut self) -> Used {
        self.ann
            .use_entity(self.mob, InteractionHand::MainHand)
            .await
            .unwrap();
        let got = self.bob.others_for(Duration::from_secs(1)).await.unwrap();
        let own = self.ann.seen_for(Duration::from_millis(500)).await.unwrap();
        let screen = own.iter().rev().find_map(|s| match s {
            Seen::Screen(s) if s.window == 0 => Some(s.clone()),
            _ => None,
        });
        let told = own.iter().filter_map(|s| match s {
            Seen::Message(m) => Some(m.clone()),
            _ => None,
        });
        Used {
            told: told.collect(),
            got,
            heard: sounds(&seen(&mut self.cal, 100).await),
            own: sounds(&own),
            screen,
        }
    }
}

pub fn has(sounds: &[String], sound: &str) -> bool {
    sounds.iter().any(|s| s == sound)
}

/// [`farm_with`] in a world with physics, which mobs need to act.
pub async fn acting_farm(kind: &str, data: &str, tool: &str) -> Farm {
    let config = world("survival", 0.5, None).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    Box::pin(farm_in(kind, data, tool, &config)).await
}

/// A farm whose mob Ann leads, and who then holds `tool`.
pub async fn led(kind: &str, tool: &str) -> Farm {
    let mut farm = acting_farm(kind, "", "lead").await;
    let linked = |o: &Other| matches!(o, Other::Linked { dest, .. } if *dest != 0);
    farm.ann
        .use_entity(farm.mob, InteractionHand::MainHand)
        .await
        .unwrap();
    others_until(&mut farm.bob, |got| got.iter().any(linked)).await;
    // The lead is used up, so the tool takes its slot.
    farm.instance.command(&format!("give Ann {tool}"));
    farm.ann.seen_for(Duration::from_millis(500)).await.unwrap();
    farm
}

pub fn untied(of: &[Other]) -> bool {
    of.iter()
        .any(|o| matches!(o, Other::Linked { dest: 0, .. }))
}
