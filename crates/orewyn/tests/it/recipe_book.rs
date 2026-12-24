//! The recipe book: unlocking, its settings, placing a recipe by a click, and keeping it all
//! (milestone 0.5.1).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::building::{item, joined, providers, start, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, RecipeBookType};
use orewyn::tools::testclient::{BookSeen, Recipe};

const PLACED: [i32; 3] = [2, 63, 0];

/// A player with the packets of its join, which say what its book holds.
async fn with_book(instance: &Instance, name: &str) -> Player {
    let mut player = Player::new(join(instance, name).await.0);
    player.wait(1_500).await;
    player
}

/// The recipes that joined the book since the last call, and whether they replaced it.
fn added(player: &mut Player) -> Vec<(bool, Vec<Recipe>)> {
    std::mem::take(&mut player.book)
        .into_iter()
        .filter_map(|b| match b {
            BookSeen::Added { replace, recipes } => Some((replace, recipes)),
            _ => None,
        })
        .collect()
}

/// Unlocks a recipe by command and returns the ID that the client clicks it by.
async fn unlock(instance: &Instance, ann: &mut Player, recipe: &str) -> i32 {
    ann.book.clear();
    instance.command(&format!("recipe give Ann {recipe}"));
    ann.wait(400).await;
    added(ann)[0].1[0].id
}

async fn open(instance: &Instance, ann: &mut Player, block: &str, at: [i32; 3]) {
    instance.command(&format!("give Ann {block}"));
    ann.wait(300).await;
    ann.use_on([at[0], at[1] - 1, at[2]]).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(at).await;
}

#[tokio::test]
async fn a_crafted_recipe_is_unlocked_placed_from_the_book_and_kept_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = with_book(&instance, "Ann").await;
    // As in vanilla, the first tick rewards the recipe of the crafting table.
    let empty = BookSeen::Added {
        replace: true,
        recipes: Vec::new(),
    };
    let settings = BookSeen::Settings([(false, false); 4]);
    assert_eq!(ann.book[..2], [settings, empty]);
    let table = added(&mut ann).pop().unwrap().1;
    assert_eq!(table[0].result, Some((item("crafting_table"), 1)));
    ann.book.clear();
    // A first log unlocks planks, as their advancement rewards them in vanilla, with a
    // toast and a highlight.
    instance.command("give Ann oak_log 4");
    ann.wait(300).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.click(0, 0, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    let got = added(&mut ann);
    assert!(got.iter().all(|(replace, _)| !replace), "{got:?}");
    let mut recipes = got.iter().flat_map(|(_, recipes)| recipes);
    let planks = recipes.find(|r| r.result == Some((item("oak_planks"), 4)));
    let planks = planks.unwrap_or_else(|| panic!("{got:?}"));
    assert_eq!(planks.flags, 3);
    let planks = planks.id;
    // Put the planks and the logs away, and the grid is empty again.
    ann.pick(37).await;
    ann.click(0, 1, 0, ContainerInput::QuickMove).await;
    ann.wait(300).await;
    assert_eq!(ann.own.total(item("oak_log")), 3);

    // Each click adds one; a shift click takes all.
    for count in [1, 2] {
        ann.client.place_recipe(0, planks, false).await.unwrap();
        ann.wait(400).await;
        assert_eq!(ann.own.at(1), some("oak_log", count));
        assert_eq!(ann.own.at(0), some("oak_planks", 4));
    }
    ann.client.place_recipe(0, planks, true).await.unwrap();
    ann.wait(400).await;
    assert_eq!(ann.own.at(1), some("oak_log", 3));
    assert_eq!(ann.own.total(item("oak_log")), 3);

    ann.client
        .book_settings(RecipeBookType::Crafting, true, true)
        .await
        .unwrap();
    ann.client
        .book_settings(RecipeBookType::Smoker, true, false)
        .await
        .unwrap();
    ann.client.see_recipe(planks).await.unwrap();
    ann.wait(300).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let ann = with_book(&instance, "Ann").await;
    let off = (false, false);
    let [
        settings,
        BookSeen::Added {
            replace: true,
            recipes,
        },
    ] = ann.book.as_slice()
    else {
        panic!("{:?}", ann.book);
    };
    let kept = BookSeen::Settings([(true, true), off, off, (true, false)]);
    assert_eq!(settings, &kept);
    let seen = Recipe {
        id: planks,
        result: Some((item("oak_planks"), 4)),
        flags: 0,
    };
    assert!(recipes.contains(&seen), "{recipes:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_table_takes_the_pattern_of_a_recipe_and_shows_a_ghost_without_the_items() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let chest = unlock(&instance, &mut ann, "chest").await;
    let pickaxe = unlock(&instance, &mut ann, "wooden_pickaxe").await;
    open(&instance, &mut ann, "crafting_table", PLACED).await;
    let window = ann.window();

    ann.book.clear();
    ann.client.place_recipe(window, chest, false).await.unwrap();
    ann.wait(400).await;
    assert_eq!(
        ann.book,
        [BookSeen::Ghost(window, Some((item("chest"), 1)))]
    );

    instance.command("give Ann oak_planks 8");
    instance.command("give Ann stick 2");
    ann.wait(300).await;
    ann.client.place_recipe(window, chest, false).await.unwrap();
    ann.wait(400).await;
    let grid = |ann: &Player| -> Vec<usize> {
        let slots = ann.screen().slots.iter();
        slots.map(|s| s.0).filter(|s| (1..10).contains(s)).collect()
    };
    assert_eq!(grid(&ann), [1, 2, 3, 4, 6, 7, 8, 9]);
    assert_eq!(ann.screen().at(0), some("chest", 1));

    // Another recipe takes the chest's planks back and lays its own pattern.
    ann.client
        .place_recipe(window, pickaxe, false)
        .await
        .unwrap();
    ann.wait(400).await;
    assert_eq!(grid(&ann), [1, 2, 3, 5, 8]);
    assert_eq!(ann.screen().at(0), some("wooden_pickaxe", 1));
    assert_eq!(ann.screen().total(item("oak_planks")), 8);
    assert_eq!(ann.screen().total(item("stick")), 2);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_furnace_takes_the_input_of_a_recipe_and_unlocks_what_it_cooked() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let iron = unlock(&instance, &mut ann, "iron_ingot_from_smelting_raw_iron").await;
    open(&instance, &mut ann, "furnace", PLACED).await;
    let window = ann.window();
    instance.command("give Ann raw_iron 3");
    ann.wait(300).await;
    ann.client.place_recipe(window, iron, false).await.unwrap();
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("raw_iron", 1));
    ann.client.place_recipe(window, iron, true).await.unwrap();
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("raw_iron", 3));

    // Forgotten, the recipe does nothing; taking what the furnace made unlocks it again.
    instance.command("recipe take Ann *");
    ann.wait(300).await;
    let taken = ann.book.last();
    assert!(
        matches!(taken, Some(BookSeen::Removed(ids)) if ids.contains(&iron)),
        "{taken:?}"
    );
    instance.command("give Ann coal");
    ann.wait(300).await;
    let coal = ann.screen().slots.iter().find(|s| s.1.item == item("coal"));
    let coal = i16::try_from(coal.unwrap().0).unwrap();
    ann.click(window, coal, 0, ContainerInput::QuickMove).await;
    ann.wait(11_000).await;
    ann.book.clear();
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    let got = added(&mut ann);
    // The first ingot also earns the advancements that reward recipes of iron.
    let mut unlocked = got.iter().flat_map(|(_, recipes)| recipes);
    assert!(unlocked.any(|r| r.id == iron), "{got:?}");
    // A click in the book takes what has cooked since out of the output.
    ann.wait(11_000).await;
    assert_eq!(ann.screen().at(2), some("iron_ingot", 1));
    ann.client.place_recipe(window, iron, false).await.unwrap();
    ann.wait(400).await;
    assert_eq!(ann.screen().at(2), None);
    assert_eq!(ann.screen().total(item("iron_ingot")), 2);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_cancels_clicks_in_a_container_stops_the_book_too() {
    // `test:hands` cancels clicks in containers west of x = 0.
    let dir = only("test:hands", "");
    let config = plugins::config(&dir, &world("survival", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let iron = unlock(&instance, &mut ann, "iron_ingot_from_smelting_raw_iron").await;
    open(&instance, &mut ann, "furnace", [-2, 63, 0]).await;
    let window = ann.window();
    instance.command("give Ann raw_iron");
    ann.wait(300).await;
    ann.client.place_recipe(window, iron, false).await.unwrap();
    ann.wait(600).await;
    assert_eq!(ann.screen().at(0), None);
    assert_eq!(ann.screen().total(item("raw_iron")), 1);
    instance.shutdown().await;
}
