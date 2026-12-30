//! What the tests of the recipe book start from.

use crate::common::building::item;
use crate::common::inventory::{Player, some};
use crate::common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{BookSeen, Recipe};

/// A player with the packets of its join, which say what its book holds: at least `entries`.
pub(super) async fn with_book(instance: &Instance, name: &str, entries: usize) -> Player {
    let mut player = Player::new(join(instance, name).await.0);
    player.until(|p| p.book.len() >= entries).await;
    player
}

/// The recipes that joined the book since the last call, and whether they replaced it.
pub(super) fn added(player: &mut Player) -> Vec<(bool, Vec<Recipe>)> {
    std::mem::take(&mut player.book)
        .into_iter()
        .filter_map(|b| match b {
            BookSeen::Added { replace, recipes } => Some((replace, recipes)),
            _ => None,
        })
        .collect()
}

/// Unlocks a recipe by command and returns the ID that the client clicks it by.
pub(super) async fn unlock(instance: &Instance, ann: &mut Player, recipe: &str) -> i32 {
    ann.book.clear();
    instance.command(&format!("recipe give Ann {recipe}"));
    // The first tick rewards the crafting table, which may still be on its way.
    let table = Some((item("crafting_table"), 1));
    let given = |b: &BookSeen| match b {
        BookSeen::Added { recipes, .. } => recipes.iter().find(|r| r.result != table).map(|r| r.id),
        _ => None,
    };
    ann.until(|p| p.book.iter().any(|b| given(b).is_some()))
        .await;
    let id = ann.book.iter().find_map(given);
    id.expect("the recipe is in the book")
}

/// Whether `change` added a recipe that `wanted` holds for.
pub(super) fn adds(change: &BookSeen, wanted: impl Fn(&Recipe) -> bool) -> bool {
    matches!(change, BookSeen::Added { recipes, .. } if recipes.iter().any(wanted))
}

/// Places `block`, which Ann does not hold yet, and opens it with an empty hand.
pub(super) async fn open(instance: &Instance, ann: &mut Player, block: &str, at: [i32; 3]) {
    instance.command(&format!("give Ann {block}"));
    let held = item(block);
    ann.until(|p| p.own.total(held) == 1).await;
    ann.use_on([at[0], at[1] - 1, at[2]]).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(at).await;
    ann.until(|p| p.open.is_some()).await;
}

/// Crafts planks of the first logs, which unlocks their recipe, and returns its ID.
pub(super) async fn craft_planks(instance: &Instance, ann: &mut Player) -> i32 {
    ann.book.clear();
    // A first log unlocks planks, as their advancement rewards them in vanilla, with a
    // toast and a highlight.
    instance.command("give Ann oak_log 4");
    let logs = some("oak_log", 4);
    ann.until(|p| p.own.at(36) == logs).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.click(0, 0, 0, ContainerInput::Pickup).await;
    let made = Some((item("oak_planks"), 4));
    let (left, crafted) = (some("oak_log", 3), some("oak_planks", 4));
    let unlocked = |b: &BookSeen| adds(b, |r| r.result == made);
    ann.until(|p| p.own.at(1) == left && p.own.cursor == crafted && p.book.iter().any(unlocked))
        .await;
    let got = added(ann);
    assert!(got.iter().all(|(replace, _)| !replace), "{got:?}");
    let mut recipes = got.iter().flat_map(|(_, recipes)| recipes);
    let planks = recipes.find(|r| r.result == made);
    let planks = planks.unwrap_or_else(|| panic!("{got:?}"));
    assert_eq!(planks.flags, 3);
    // Put the planks and the logs away, and the grid is empty again.
    ann.pick(37).await;
    ann.click(0, 1, 0, ContainerInput::QuickMove).await;
    let logs = item("oak_log");
    ann.until(|p| p.own.at(1).is_none() && p.own.at(37) == crafted && p.own.total(logs) == 3)
        .await;
    planks.id
}

/// Each click adds one; a shift click takes all.
pub(super) async fn place_planks(ann: &mut Player, planks: i32) {
    let made = some("oak_planks", 4);
    for (count, all) in [(1, false), (2, false), (3, true)] {
        ann.client.place_recipe(0, planks, all).await.unwrap();
        let grid = some("oak_log", count);
        ann.until(|p| p.own.at(1) == grid && p.own.at(0) == made)
            .await;
    }
    assert_eq!(ann.own.total(item("oak_log")), 3);
}
