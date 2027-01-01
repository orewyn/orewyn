//! A client earns advancements by what it does, sees the toast and the message, and
//! finds them again after a restart.

mod creatures;
mod deeds;
mod falls;
mod items;
mod places;
mod shots;
mod spyglass;

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::folders::vanilla_advancements;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::answers::up_to_now;
use crate::common::building::{joined, start, world};
use crate::common::inventory::Player;
use crate::common::worlds::join;

const GROUND: [i32; 3] = [2, 62, 0];

/// All that the client has been told about its advancements.
#[derive(Default)]
pub(crate) struct Told {
    toasts: Vec<String>,
    obtained: Vec<(String, String)>,
    messages: Vec<String>,
}

impl Told {
    pub(crate) fn has(&self, advancement: &str, criterion: &str) -> bool {
        self.has_of(&format!("minecraft:{advancement}"), criterion)
    }

    /// As [`Told::has`], with the namespace.
    pub(crate) fn has_of(&self, id: &str, criterion: &str) -> bool {
        self.obtained
            .contains(&(id.to_owned(), criterion.to_owned()))
    }

    /// Whether a message with `text` came with what was taken.
    pub(crate) fn said(&self, text: &str) -> bool {
        self.messages.iter().any(|m| m.contains(text))
    }

    /// Whether the client was told of an advancement that shows a toast.
    pub(crate) fn toast(&self, id: &str) -> bool {
        self.toasts.iter().any(|t| t == id)
    }

    pub(crate) fn take(&mut self, got: Vec<Seen>) {
        for event in got {
            match event {
                Seen::Advancements { toasts, obtained } => {
                    self.toasts.extend(toasts);
                    self.obtained.extend(obtained);
                }
                Seen::Message(message) => self.messages.push(message),
                _ => {}
            }
        }
    }

    /// Listens until the criterion arrives.
    pub(crate) async fn hear(
        &mut self,
        client: &mut TestClient,
        advancement: &str,
        criterion: &str,
    ) {
        let id = format!("minecraft:{advancement}");
        self.hear_of(client, &id, criterion).await;
    }

    /// As [`Told::hear`], with the namespace.
    pub(crate) async fn hear_of(&mut self, client: &mut TestClient, id: &str, criterion: &str) {
        let until = clock::now() + Duration::from_secs(20);
        while !self.has_of(id, criterion) {
            assert!(
                clock::now() < until,
                "no {id} {criterion}: {:?}",
                self.obtained
            );
            let got = client.seen_in(Duration::from_millis(100)).await;
            let got = got.unwrap_or_else(|e| panic!("{e}: {:#?}", crate::common::logs::lines()));
            self.take(got);
        }
    }
}

async fn give_and_use(instance: &Instance, ann: &mut Player, block: &str, held: &str) {
    let [x, y, z] = GROUND;
    instance.command(&format!("setblock {x} {y} {z} {block}"));
    instance.command("clear Ann");
    instance.command(&format!("give Ann {held}"));
    up_to_now(instance, &mut ann.client).await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on(GROUND).await;
}

#[tokio::test]
async fn what_a_player_does_earns_advancements_that_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let config = world("survival", 0.5, Some(&folder));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut told = Told::default();

    instance.command("give Ann crafting_table");
    told.hear(&mut ann.client, "story/root", "crafting_table")
        .await;
    instance.command("give Ann cobblestone");
    told.hear(&mut ann.client, "story/mine_stone", "get_stone")
        .await;
    assert!(
        told.toasts
            .contains(&"minecraft:story/mine_stone".to_owned()),
        "{:?}",
        told.toasts
    );
    assert!(
        told.messages
            .iter()
            .any(|m| m.contains("chat.type.advancement.task") && m.contains("Ann")),
        "{:?}",
        told.messages
    );

    // Then deeds of advancements that the client does not show yet, because nothing
    // above them is done: the saved file has them.
    give_and_use(&instance, &mut ann, "copper_block", "honeycomb").await;
    give_and_use(&instance, &mut ann, "waxed_copper_block", "iron_axe").await;
    // Dry farmland with no crop turns to dirt at a random tick, so it starts wet.
    give_and_use(&instance, &mut ann, "farmland[moisture=7]", "wheat_seeds").await;
    let [x, y, z] = GROUND;
    instance.command(&format!(
        "setblock {x} {y} {z} chest{{LootTable:\"minecraft:chests/bastion_other\"}}"
    ));
    instance.command("clear Ann");
    up_to_now(&instance, &mut ann.client).await;
    ann.use_on(GROUND).await;
    ann.until(|p| p.opened.is_some()).await;
    ann.close().await;
    instance.command("setblock 0 63 0 end_gateway");
    // Twice the second of game time that `location` waits for.
    let end = instance.kernel_stats().ticks() + 40;
    while instance.kernel_stats().ticks() < end {
        ann.wait(100).await;
    }
    drop(ann);
    instance.shutdown().await;

    let saved = saved(&folder);
    for (advancement, criterion) in [
        ("adventure/adventuring_time", "minecraft:plains"),
        ("husbandry/plant_seed", "wheat"),
        ("husbandry/wax_on", "wax_on"),
        ("husbandry/wax_off", "wax_off"),
        ("nether/loot_bastion", "loot_bastion_other"),
        ("end/enter_end_gateway", "entered_end_gateway"),
    ] {
        earned(&saved, advancement, criterion);
    }

    let instance = start(&config, "stone").await;
    // Not `joined`, which reads past the screen that a join sends.
    let (mut ann, _) = join(&instance, "Ann").await;
    let mut told = Told::default();
    told.hear(&mut ann, "story/mine_stone", "get_stone").await;
    instance.shutdown().await;
}

/// The advancements file of the one player of the world in `folder`.
pub(crate) fn saved(folder: &Path) -> serde_json::Value {
    let files = folder.join("players/advancements");
    let file = std::fs::read_dir(files).unwrap().next().unwrap().unwrap();
    serde_json::from_str(&std::fs::read_to_string(file.path()).unwrap()).unwrap()
}

pub(crate) fn earned(saved: &serde_json::Value, advancement: &str, criterion: &str) {
    let criteria = &saved[format!("minecraft:{advancement}")]["criteria"];
    assert!(criteria[criterion].is_string(), "{advancement}: {saved:#}");
}

#[tokio::test]
async fn an_advancement_is_announced_only_while_the_rule_holds() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut told = Told::default();
    // The table opens the tab, so that the client is shown what follows.
    instance.command("give Ann crafting_table");
    told.hear(&mut ann, "story/root", "crafting_table").await;
    for (shown, item, advancement, criterion) in [
        (false, "cobblestone", "story/mine_stone", "get_stone"),
        (
            true,
            "stone_pickaxe",
            "story/upgrade_tools",
            "stone_pickaxe",
        ),
    ] {
        instance.command(&format!("gamerule show_advancement_messages {shown}"));
        instance.command(&format!("give Ann {item}"));
        told.hear(&mut ann, advancement, criterion).await;
        told.take(up_to_now(&instance, &mut ann).await);
        let announced = told
            .messages
            .iter()
            .any(|m| m.contains("chat.type.advancement"));
        assert_eq!(announced, shown, "{:?}", told.messages);
    }
    instance.shutdown().await;
}
