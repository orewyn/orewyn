//! The recipe book: unlocking, its settings, placing a recipe by a click, and keeping it all
//! (milestone 0.5.1).

mod setup;

use crate::common;
use crate::common::clock::count_ticks;
use crate::common::recipes;
use setup::{added, adds, craft_planks, open, place_planks, unlock, with_book};

use common::building::{item, joined, providers, start, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, RecipeBookType};
use orewyn::tools::testclient::{BookSeen, Recipe};

const PLACED: [i32; 3] = [2, 63, 0];

#[tokio::test]
async fn a_crafted_recipe_is_unlocked_placed_from_the_book_and_kept_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    recipes::pack(&dir.path().join("world"));
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = with_book(&instance, "Ann", 3).await;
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
    let planks = craft_planks(&instance, &mut ann).await;
    place_planks(&mut ann, planks).await;

    ann.client
        .book_settings(RecipeBookType::Crafting, true, true)
        .await
        .unwrap();
    ann.client
        .book_settings(RecipeBookType::Smoker, true, false)
        .await
        .unwrap();
    ann.client.see_recipe(planks).await.unwrap();
    // Those are handled by the time that a click after them shows.
    let planks_stack = some("oak_planks", 4);
    ann.pick(37).await;
    ann.until(|p| p.own.cursor == planks_stack).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = with_book(&instance, "Ann", 2).await;
    // The first tick, which would add to the book, is over before a command shows.
    instance.command("title Ann actionbar \"done\"");
    ann.until(|p| !p.bar.is_empty()).await;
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
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let chest = unlock(&instance, &mut ann, "chest").await;
    let pickaxe = unlock(&instance, &mut ann, "wooden_pickaxe").await;
    open(&instance, &mut ann, "crafting_table", PLACED).await;
    let window = ann.window();

    ann.book.clear();
    ann.client.place_recipe(window, chest, false).await.unwrap();
    ann.until(|p| !p.book.is_empty()).await;
    assert_eq!(
        ann.book,
        [BookSeen::Ghost(window, Some((item("chest"), 1)))]
    );

    instance.command("give Ann oak_planks 8");
    instance.command("give Ann stick 2");
    let (planks, stick) = (item("oak_planks"), item("stick"));
    let held = |p: &Player| {
        let screen = p.open.as_ref();
        screen.is_some_and(|s| s.total(planks) == 8 && s.total(stick) == 2)
    };
    ann.until(held).await;
    ann.client.place_recipe(window, chest, false).await.unwrap();
    let grid = |ann: &Player| -> Vec<usize> {
        let slots = ann.screen().slots.iter();
        slots.map(|s| s.0).filter(|s| (1..10).contains(s)).collect()
    };
    let made = some("chest", 1);
    ann.until(|p| grid(p) == [1, 2, 3, 4, 6, 7, 8, 9] && p.shows(&[(0, made)]))
        .await;

    // Another recipe takes the chest's planks back and lays its own pattern.
    ann.client
        .place_recipe(window, pickaxe, false)
        .await
        .unwrap();
    let made = some("wooden_pickaxe", 1);
    ann.until(|p| grid(p) == [1, 2, 3, 5, 8] && p.shows(&[(0, made)]) && held(p))
        .await;
    assert_eq!(ann.screen().total(item("oak_planks")), 8);
    assert_eq!(ann.screen().total(item("stick")), 2);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_furnace_takes_the_input_of_a_recipe_and_unlocks_what_it_cooked() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let iron = unlock(&instance, &mut ann, "iron_ingot_from_smelting_raw_iron").await;
    open(&instance, &mut ann, "furnace", PLACED).await;
    let window = ann.window();
    instance.command("give Ann raw_iron 3");
    let raw = item("raw_iron");
    ann.until(|p| p.open.as_ref().is_some_and(|s| s.total(raw) == 3))
        .await;
    ann.client.place_recipe(window, iron, false).await.unwrap();
    ann.until_shows(&[(0, some("raw_iron", 1))]).await;
    ann.client.place_recipe(window, iron, true).await.unwrap();
    ann.until_shows(&[(0, some("raw_iron", 3))]).await;

    // Forgotten, the recipe does nothing; taking what the furnace made unlocks it again.
    instance.command("recipe take Ann *");
    ann.until(|p| matches!(p.book.last(), Some(BookSeen::Removed(ids)) if ids.contains(&iron)))
        .await;
    let taken = ann.book.last();
    assert!(
        matches!(taken, Some(BookSeen::Removed(ids)) if ids.contains(&iron)),
        "{taken:?}"
    );
    instance.command("give Ann coal");
    let fuel = item("coal");
    ann.until(|p| p.open.as_ref().is_some_and(|s| s.total(fuel) == 1))
        .await;
    let coal = ann.screen().slots.iter().find(|s| s.1.item == fuel);
    let coal = i16::try_from(coal.unwrap().0).unwrap();
    ann.click(window, coal, 0, ContainerInput::QuickMove).await;
    let ingot = some("iron_ingot", 1);
    ann.until_shows(&[(2, ingot)]).await;
    ann.book.clear();
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    let unlocks = |b: &BookSeen| adds(b, |r| r.id == iron);
    let ingots = item("iron_ingot");
    ann.until(|p| {
        let mut slots = p.open.iter().flat_map(|s| &s.slots);
        // The ingot is in the inventory, below the slots of the furnace.
        slots.any(|s| s.0 > 2 && s.1.item == ingots) && p.book.iter().any(unlocks)
    })
    .await;
    let got = added(&mut ann);
    // The first ingot also earns the advancements that reward recipes of iron.
    let mut unlocked = got.iter().flat_map(|(_, recipes)| recipes);
    assert!(unlocked.any(|r| r.id == iron), "{got:?}");
    // A click in the book takes what has cooked since out of the output.
    ann.until_shows(&[(2, ingot)]).await;
    ann.client.place_recipe(window, iron, false).await.unwrap();
    ann.until(|p| p.shows(&[(2, None)]) && p.screen().total(ingots) == 2)
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_cancels_clicks_in_a_container_stops_the_book_too() {
    // `test:hands` cancels clicks in containers west of x = 0.
    let dir = only("test:hands");
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let config = plugins::config(&dir, &world("survival", 0.5, Some(&folder)));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let iron = unlock(&instance, &mut ann, "iron_ingot_from_smelting_raw_iron").await;
    open(&instance, &mut ann, "furnace", [-2, 63, 0]).await;
    let window = ann.window();
    instance.command("give Ann raw_iron");
    let raw = item("raw_iron");
    ann.until(|p| p.open.as_ref().is_some_and(|s| s.total(raw) == 1))
        .await;
    ann.client.place_recipe(window, iron, false).await.unwrap();
    // The book's click is handled by the time that a use after it is acknowledged.
    ann.use_on([1, 62, 0]).await;
    ann.stays(600, |p| p.shows(&[(0, None)]) && p.screen().total(raw) == 1)
        .await;
    instance.shutdown().await;
}
