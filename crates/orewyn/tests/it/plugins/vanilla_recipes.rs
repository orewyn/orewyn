//! `host:recipes` with `vanilla:crafting` off: a plugin turns on vanilla's crafting and
//! stonecutting recipes, and another removes and replaces some of them.

use crate::common;
use crate::common::clock::hurry;

use common::inventory::{Player, some};
use common::plugins;
use common::reload::{self, Running};
use orewyn::tools::testclient::{BookSeen, Stack};

use super::recipes::{WORLD, player, station};

const VANILLA: &str = "test:vanilla-recipes";
const ITEMS: [&str; 7] = [
    "spruce_log",
    "oak_log",
    "birch_log",
    "coal",
    "stick",
    "leather_helmet",
    "red_dye",
];

/// What the player's own grid makes with the hotbar stacks `from` in these grid slots.
async fn grid(player: &mut Player, places: &[(i16, i16)]) -> Option<Stack> {
    for (from, to) in places {
        player.pick(36 + from).await;
        player.pick(*to).await;
    }
    player.synced().await;
    let made = player.own.at(0);
    for (from, to) in places {
        player.pick(*to).await;
        player.pick(36 + from).await;
    }
    player.synced().await;
    made
}

/// What the stonecutter makes of the hotbar slot 0 with its first button.
async fn cut(running: &Running, player: &mut Player, x: i32) -> Option<Stack> {
    station(running, player, x, "stonecutter", &[0]).await;
    let window = player.window();
    player.client.click_button(window, 0).await.unwrap();
    player.synced().await;
    player.screen().at(1)
}

/// Whether `recipe give` puts a recipe into Ann's book whose result is `result`.
async fn in_book(running: &Running, ann: &mut Player, recipe: &str, result: &Stack) -> bool {
    ann.book.clear();
    running
        .instance
        .command(&format!("recipe give Ann {recipe}"));
    ann.console_ran(&running.instance).await;
    ann.book.iter().any(|seen| match seen {
        BookSeen::Added { recipes, .. } => recipes
            .iter()
            .any(|r| r.result == Some((result.item, result.count))),
        _ => false,
    })
}

/// Shift clicks `items` into a station and returns the stacks of its first `slots` slots.
async fn unclaimed(
    running: &Running,
    player: &mut Player,
    block: &str,
    items: &[&str],
    slots: usize,
) -> Vec<Option<Stack>> {
    if player.open.is_some() {
        player.close().await;
    }
    running.instance.command("clear Cid");
    for item in items {
        running.instance.command(&format!("give Cid {item}"));
    }
    player.console_ran(&running.instance).await;
    let from: Vec<i16> = (0..).take(items.len()).collect();
    station(running, player, 16, block, &from).await;
    player.synced().await;
    let got: Vec<_> = (0..slots).map(|slot| player.screen().at(slot)).collect();
    // Nothing is made of them later either.
    let as_before = |p: &Player| (0..slots).all(|slot| p.screen().at(slot) == got[slot]);
    player.stays(1_000, as_before).await;
    got
}

#[tokio::test]
async fn a_plugin_turns_on_vanilla_crafting_and_stonecutting() {
    hurry();
    common::logs::capture();
    let dir = plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_recipes",
        "orewyn_test_vanilla_recipes",
    ]);
    let off = "[plugins.\"vanilla:crafting\"]\nenabled = false\n";
    let extra = format!("keep-alive-interval-ms = 100\n{}{WORLD}{off}", reload::FAST);
    let mut running = reload::start(dir, &extra).await;
    let mut ann = player(&running, "Ann", 0, &ITEMS).await;

    // Shapeless, shaped and dyeing.
    assert_eq!(grid(&mut ann, &[(0, 1)]).await, some("spruce_planks", 4));
    assert_eq!(grid(&mut ann, &[(3, 1), (4, 3)]).await, some("torch", 4));
    let dyed = grid(&mut ann, &[(5, 1), (6, 2)]).await;
    assert_eq!(dyed, some("leather_helmet", 1));
    // What the other plugin, which loads first, removed and replaced.
    assert_eq!(grid(&mut ann, &[(1, 1)]).await, None);
    assert_eq!(grid(&mut ann, &[(2, 1)]).await, some("stick", 7));
    let torch = some("torch", 4).unwrap();
    assert!(in_book(&running, &mut ann, "minecraft:torch", &torch).await);

    let mut bob = player(&running, "Bob", 8, &["purpur_block"]).await;
    assert_eq!(cut(&running, &mut bob, 8).await, some("purpur_pillar", 1));

    let error = "`smelting` is no kind of vanilla recipes: `crafting` or `stonecutting`";
    let lines = common::logs::lines();
    assert!(lines.iter().any(|l| l.contains(error)), "{lines:?}");

    // No other station gets vanilla's recipes. The furnace takes no iron, which no recipe
    // cooks, and burns no coal.
    let mut cid = player(&running, "Cid", 16, &[]).await;
    let got = unclaimed(&running, &mut cid, "furnace", &["raw_iron", "coal"], 3).await;
    assert_eq!(got, [None, some("coal", 1), None]);
    let smith = [
        "netherite_upgrade_smithing_template",
        "diamond_sword",
        "netherite_ingot",
    ];
    let got = unclaimed(&running, &mut cid, "smithing_table", &smith, 4).await;
    assert_eq!(got[3], None, "{got:?}");
    let brew = [
        "potion[potion_contents={potion:\"minecraft:water\"}]",
        "nether_wart",
        "blaze_powder",
    ];
    let got = unclaimed(&running, &mut cid, "brewing_stand", &brew, 4).await;
    // The stand takes the bottle, and no wart, which no recipe brews.
    assert!(got[0].is_some() && got[3].is_none(), "{got:?}");
    // Turned off, only what plugins add is left.
    let from = common::logs::lines().len();
    running.dir.toggles.push((VANILLA.to_owned(), false));
    running.save_config();
    assert!(running.reload_applied(from, VANILLA).await);
    ann.synced().await;
    assert_eq!(grid(&mut ann, &[(0, 1)]).await, None);
    assert_eq!(grid(&mut ann, &[(2, 1)]).await, some("stick", 7));
    assert!(!in_book(&running, &mut ann, "minecraft:torch", &torch).await);
    let mut dee = player(&running, "Dee", 24, &["purpur_block"]).await;
    assert_eq!(cut(&running, &mut dee, 24).await, None);
    running.shutdown().await;
}
