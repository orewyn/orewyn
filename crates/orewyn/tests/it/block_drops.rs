//! Broken blocks drop what vanilla's loot tables give (milestone 0.5.0).

use crate::common::clock::hurry;
mod buckets;
mod creative_tools;
mod experience;
mod kept;
mod left_behind;

use crate::common;
use crate::common::clock::count_ticks;
use crate::common::scene;

use common::building::{
    dig, inventory, item, joined, passes, providers, seen_until_ack, start, state, state_of, world,
};
use common::logs;
use common::plugins::{config, stage};
use common::portals::becomes;
use common::worlds::{nothing_for, seen_for_ticks, seen_until, stays};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Dropped, Seen, TestClient};

/// The block on the floor that the tests break.
const AT: [i32; 3] = [2, 63, 0];

/// The items that came to lie in the world.
fn dropped(got: &[Seen]) -> Vec<i32> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Dropped(Dropped::Item(_, stack)) => Some(stack.item),
            _ => None,
        })
        .collect()
}

fn item_drop(s: &Seen) -> bool {
    matches!(s, Seen::Dropped(Dropped::Item(..)))
}

/// What dropped, once `n` items are there, `got` included, and no more follow.
async fn drops(ann: &mut TestClient, mut got: Vec<Seen>, n: usize) -> Vec<i32> {
    let have = dropped(&got).len();
    got.extend(seen_until(ann, |_, more| have + dropped(more).len() >= n).await);
    nothing_for(ann, 1_000, item_drop).await;
    dropped(&got)
}

async fn with(mode: &str, held: Option<&str>) -> (Instance, TestClient) {
    let instance = scene::start(&world(mode, 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    if let Some(held) = held {
        scene::give(&instance, "Ann", held, 1);
        let holds = |got: &[Seen]| inventory(got).is_some_and(|s| s.at(36).is_some());
        seen_until(&mut ann, |_, got| holds(got)).await;
    }
    (instance, ann)
}

/// Digs the block at [`AT`], long enough for stone by hand, and returns the `n` items that
/// dropped.
async fn mine(instance: &Instance, ann: &mut TestClient, n: usize) -> Vec<i32> {
    dig(ann, PlayerActionKind::StartDestroyBlock, AT, 1).await;
    let mut got = seen_until_ack(ann, 1).await;
    got.extend(seen_for_ticks(instance, ann, 160).await);
    dig(ann, PlayerActionKind::StopDestroyBlock, AT, 2).await;
    got.extend(seen_until_ack(ann, 2).await);
    let air = state("air");
    got.extend(seen_until(ann, |c, _| c.block_at(AT[0], AT[1], AT[2]) == air).await);
    drops(ann, got, n).await
}

#[tokio::test]
async fn stone_drops_cobblestone_only_for_a_pickaxe() {
    hurry();
    for (held, want) in [
        (Some("netherite_pickaxe"), vec![item("cobblestone")]),
        (None, Vec::new()),
    ] {
        let (instance, mut ann) = with("survival", held).await;
        scene::block(&instance, [2, 63, 0], "stone");
        passes(&mut ann, AT, "stone").await;
        let got = mine(&instance, &mut ann, want.len()).await;
        assert_eq!(got, want, "{held:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_torch_drops_when_the_block_under_it_goes() {
    hurry();
    let (instance, mut ann) = with("survival", None).await;
    scene::block(&instance, [2, 63, 0], "dirt");
    scene::block(&instance, [2, 64, 0], "torch");
    passes(&mut ann, [2, 64, 0], "torch").await;
    let mut got = mine(&instance, &mut ann, 2).await;
    got.sort_unstable();
    let mut want = [item("dirt"), item("torch")];
    want.sort_unstable();
    assert_eq!(got, want);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_chain_of_neighbour_updates_is_cut_at_the_configured_limit() {
    hurry();
    // With 1 only the first neighbour hears of the change, so the torch above never does.
    for limit in [1, 0] {
        let config = world("survival", 0.5, None).replacen(
            "[worlds]\n",
            &format!("[worlds]\nmax-chained-neighbor-updates = {limit}\n"),
            1,
        );
        let instance = scene::start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        scene::block(&instance, [2, 63, 0], "dirt");
        scene::block(&instance, [2, 64, 0], "torch");
        becomes(&mut ann, [2, 64, 0], state("torch")).await;
        scene::block(&instance, [2, 63, 0], "air");
        becomes(&mut ann, AT, state("air")).await;
        if limit == 0 {
            becomes(&mut ann, [2, 64, 0], state("air")).await;
        } else {
            stays(&mut ann, 1_000, |c| c.block_at(2, 64, 0) == state("torch")).await;
        }
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn nothing_drops_in_creative_or_with_the_rule_off() {
    hurry();
    let (instance, mut ann) = with("creative", None).await;
    scene::block(&instance, [2, 63, 0], "dirt");
    passes(&mut ann, AT, "dirt").await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, AT, 1).await;
    let mut got = seen_until_ack(&mut ann, 1).await;
    let air = state("air");
    got.extend(seen_until(&mut ann, |c, _| c.block_at(AT[0], AT[1], AT[2]) == air).await);
    assert_eq!(drops(&mut ann, got, 0).await, Vec::<i32>::new());
    instance.shutdown().await;

    let (instance, mut ann) = with("survival", None).await;
    scene::gamerule(&instance, "block_drops", false);
    scene::block(&instance, [2, 63, 0], "dirt");
    passes(&mut ann, AT, "dirt").await;
    assert_eq!(mine(&instance, &mut ann, 0).await, Vec::<i32>::new());
    instance.shutdown().await;
}

#[tokio::test]
async fn setblock_and_fill_destroy_spill_a_container() {
    let cases: [(&str, &[&str]); 2] = [
        ("chest", &["chest", "diamond"]),
        // It drops once, as an item that keeps its contents.
        ("shulker_box", &["shulker_box"]),
    ];
    for command in [
        "setblock 2 63 0 air destroy",
        "fill 2 63 0 2 63 0 air destroy",
    ] {
        for (block, names) in cases {
            // A floor of its own: a drop merges into an equal one that still lies there,
            // and the client sees that stack again.
            let (instance, mut ann) = with("survival", None).await;
            let items = r#"{Items:[{Slot:0b,id:"minecraft:diamond",count:3}]}"#;
            scene::block(&instance, AT, &format!("{block}{items}"));
            passes(&mut ann, AT, block).await;
            instance.command(command);
            let mut got = drops(&mut ann, Vec::new(), names.len()).await;
            got.sort_unstable();
            let mut want: Vec<i32> = names.iter().map(|n| item(n)).collect();
            want.sort_unstable();
            assert_eq!(got, want, "{command} on {block}");
            instance.shutdown().await;
        }
    }
}

#[tokio::test]
async fn a_torch_drops_when_water_washes_it_away_but_not_for_lava() {
    hurry();
    for (fluid, want) in [("water", vec![item("torch")]), ("lava", Vec::new())] {
        let (instance, mut ann) = with("survival", None).await;
        scene::block(&instance, [3, 63, 0], "torch");
        passes(&mut ann, [3, 63, 0], "torch").await;
        scene::block(&instance, [4, 63, 0], fluid);
        // The fluid takes the torch's place: lava flows every 30 ticks.
        let torch = state_of("torch");
        let got = seen_until(&mut ann, |c, _| c.block_at(3, 63, 0) != torch).await;
        let got = drops(&mut ann, got, want.len()).await;
        assert_eq!(got, want, "{fluid}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn leaves_that_a_plugin_decays_drop_their_loot() {
    let manifest = "id = \"test:crops\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:blocks/write\", \"host:log/write\", \"host:players/state\", \"host:display/write\", \"host:progress/write\"]\n\
         [blocks]\n\"minecraft:oak_leaves\" = [\"random-tick\"]\n";
    let dir = scene::add(stage(&[("orewyn_test_crops", &[manifest.to_owned()])]));
    let config = config(&dir, &world("survival", 0.5, None));
    let providers = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::gamerule(&instance, "random_tick_speed", 4096);
    scene::fill(
        &instance,
        [2, 64, -3],
        [8, 68, 3],
        "oak_leaves[distance=7,persistent=false]",
    );
    let loot = [item("oak_sapling"), item("stick"), item("apple")];
    let air = state("air");
    let decayed = |c: &TestClient| {
        (2..=8).all(|x| (64..=68).all(|y| (-3..=3).all(|z| c.block_at(x, y, z) == air)))
    };
    let got = seen_until(&mut ann, |c, got| !dropped(got).is_empty() && decayed(c)).await;
    let other = |s: &Seen| matches!(s, Seen::Dropped(Dropped::Item(_, stack)) if !loot.contains(&stack.item));
    nothing_for(&mut ann, 1_000, other).await;
    let got = dropped(&got);
    assert!(!got.is_empty(), "245 leaves drop something");
    assert!(got.iter().all(|i| loot.contains(i)), "{got:?}");
    instance.shutdown().await;
}

/// Reading the tables takes longer than many ticks, so no tick may do it (issue 891).
#[tokio::test]
async fn the_loot_tables_are_read_before_anyone_breaks_a_block() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    assert!(
        logs::has_line(&["the loot tables were read"]),
        "{:#?}",
        logs::lines()
    );
    instance.shutdown().await;
}
