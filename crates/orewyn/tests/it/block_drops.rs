//! Broken blocks drop what vanilla's loot tables give (milestone 0.5.0).

use crate::common::clock::hurry;
mod buckets;
mod experience;
mod kept;
mod left_behind;

use crate::common;

use common::building::{dig, item, joined, seen_until_ack, start, state, world};
use common::logs;
use common::portals::becomes;
use common::worlds::{seen, stays};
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

async fn with(mode: &str, held: Option<&str>) -> (Instance, TestClient) {
    let instance = start(&world(mode, 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    if let Some(held) = held {
        instance.command(&format!("give Ann {held}"));
    }
    seen(&mut ann, 300).await;
    (instance, ann)
}

/// Digs the block at [`AT`], long enough for stone by hand, and returns what dropped.
async fn mine(ann: &mut TestClient) -> Vec<i32> {
    dig(ann, PlayerActionKind::StartDestroyBlock, AT, 1).await;
    let mut got = seen(ann, 8_000).await;
    dig(ann, PlayerActionKind::StopDestroyBlock, AT, 2).await;
    got.extend(seen_until_ack(ann, 2).await);
    dropped(&got)
}

#[tokio::test]
async fn stone_drops_cobblestone_only_for_a_pickaxe() {
    hurry();
    for (held, want) in [
        (Some("netherite_pickaxe"), vec![item("cobblestone")]),
        (None, Vec::new()),
    ] {
        let (instance, mut ann) = with("survival", held).await;
        instance.command("setblock 2 63 0 stone");
        seen(&mut ann, 300).await;
        assert_eq!(mine(&mut ann).await, want, "{held:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_torch_drops_when_the_block_under_it_goes() {
    hurry();
    let (instance, mut ann) = with("survival", None).await;
    instance.command("setblock 2 63 0 dirt");
    instance.command("setblock 2 64 0 torch");
    seen(&mut ann, 300).await;
    let mut got = mine(&mut ann).await;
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
        let instance = start(&config, "stone").await;
        let mut ann = joined(&instance, "Ann").await;
        instance.command("setblock 2 63 0 dirt");
        instance.command("setblock 2 64 0 torch");
        becomes(&mut ann, [2, 64, 0], state("torch")).await;
        instance.command("setblock 2 63 0 air");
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
    instance.command("setblock 2 63 0 dirt");
    seen(&mut ann, 300).await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, AT, 1).await;
    assert_eq!(
        dropped(&seen_until_ack(&mut ann, 1).await),
        Vec::<i32>::new()
    );
    instance.shutdown().await;

    let (instance, mut ann) = with("survival", None).await;
    instance.command("gamerule block_drops false");
    instance.command("setblock 2 63 0 dirt");
    seen(&mut ann, 300).await;
    assert_eq!(mine(&mut ann).await, Vec::<i32>::new());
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
            instance.command(&format!(
                r#"setblock 2 63 0 {block}{{Items:[{{Slot:0b,id:"minecraft:diamond",count:3}}]}}"#
            ));
            seen(&mut ann, 300).await;
            instance.command(command);
            let mut got = dropped(&seen(&mut ann, 1_000).await);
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
        instance.command("setblock 3 63 0 torch");
        seen(&mut ann, 300).await;
        instance.command(&format!("setblock 4 63 0 {fluid}"));
        // Lava flows every 30 ticks.
        assert_eq!(dropped(&seen(&mut ann, 4_000).await), want, "{fluid}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn leaves_that_decay_drop_their_loot() {
    let (instance, mut ann) = with("survival", None).await;
    instance.command("gamerule random_tick_speed 4096");
    instance.command("fill 2 64 -3 8 68 3 oak_leaves[distance=7,persistent=false]");
    let got = dropped(&seen(&mut ann, 4_000).await);
    let loot = [item("oak_sapling"), item("stick"), item("apple")];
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
