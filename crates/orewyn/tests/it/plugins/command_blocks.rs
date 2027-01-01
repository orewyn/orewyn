//! A plugin runs command blocks and command block minecarts
//! (`orewyn:player/set-command`).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::{
    SetCommandBlock, SetCommandMinecart,
};
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, CommandBlockFlags, CommandBlockMode, EntityDataValue, InteractionHand,
};
use orewyn::tools::testclient::protocol::{Nbt, NbtCompound, Position, VarInt};

use crate::common;
use crate::vehicles::minecarts::spawned;

use common::building::{item, standing, start_plugins, state_of, world};
use common::inventory::Player;
use common::lists::Lists;
use common::plugins;
use common::worlds::others_until;

/// Where the command block stands.
const AT: [i32; 3] = [1, 63, 2];
/// Its command: it answers with the value of the rule, which is also its result.
const RULE: &str = "gamerule random_tick_speed";

/// Listens until the player was told a line that starts with `start`, and returns it. What
/// `heard` holds already counts: one wait can bring several lines.
async fn told(player: &mut Player, heard: &mut Vec<String>, start: &str) -> String {
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        if let Some(at) = heard.iter().position(|l| l.starts_with(start)) {
            return heard.remove(at);
        }
        let log = common::logs::lines;
        assert!(clock::now() < deadline, "{start:?} {heard:?} {:#?}", log());
        heard.extend(player.wait(100).await);
    }
}

/// The block entity of the command block as the client knows it.
fn data(player: &Player) -> Option<NbtCompound> {
    let [x, y, z] = AT;
    match player.client.block_entity_at(x, y, z)?.1? {
        Nbt::Compound(data) => Some(data),
        _ => None,
    }
}

/// Clicks the command block, which opens its screen, and waits until `done` holds for what
/// the screen got.
async fn open(player: &mut Player, sequence: i32, done: impl Fn(&NbtCompound) -> bool) {
    let top = BlockFace::Up;
    player.client.use_item_on(AT, top, sequence).await.unwrap();
    player.until(|p| data(p).is_some_and(|d| done(&d))).await;
}

async fn set(player: &mut Player, command: &str) {
    let [x, y, z] = AT;
    let packet = SetCommandBlock {
        pos: Position::new(x, y, z).unwrap(),
        command: command.try_into().unwrap(),
        mode: CommandBlockMode::Redstone,
        flags: CommandBlockFlags {
            track_output: true,
            conditional: false,
            automatic: false,
        },
    };
    player.client.send_packet(&packet).await.unwrap();
}

async fn started(lists: &Lists, dir: &plugins::Dir) -> (Instance, Player, Player) {
    common::logs::capture();
    let extra = lists.toml() + &world("creative", 0.5, None);
    let instance = start_plugins(dir, &extra).await;
    let ann = standing(&instance, "Ann", 300).await;
    let bob = standing(&instance, "Bob", 300).await;
    (instance, ann, bob)
}

/// Ann places a command block, with a comparator that reads it.
async fn place_block(instance: &Instance, ann: &mut Player) {
    scene::block(instance, [2, 63, 2], "comparator[facing=west]");
    let held = item("command_block");
    ann.client.set_creative_slot(36, held).await.unwrap();
    let ground = [AT[0], AT[1] - 1, AT[2]];
    ann.client
        .use_item_on(ground, BlockFace::Up, 1)
        .await
        .unwrap();
    let [x, y, z] = AT;
    ann.until(|p| p.client.block_at(x, y, z) == state_of("command_block"))
        .await;
}

#[tokio::test]
async fn a_plugin_runs_the_command_that_an_operator_sets_on_a_command_block() {
    let lists = Lists::new("command-block");
    let dir = scene::add(plugins::package_of("orewyn_test_command_blocks"));
    let (instance, mut ann, mut bob) = started(&lists, &dir).await;
    place_block(&instance, &mut ann).await;
    let mut heard = Vec::new();
    // The screen waits for what the block holds: nothing yet.
    let top = BlockFace::Up;
    ann.client.use_item_on(AT, top, 2).await.unwrap();
    ann.until(|p| p.client.block_entity_at(AT[0], AT[1], AT[2]).is_some())
        .await;

    // Bob is no operator: the instance refuses, and the plugin hears nothing.
    set(&mut bob, "setblock 4 63 4 diamond_block").await;
    told(&mut bob, &mut Vec::new(), "advMode.notAllowed").await;

    set(&mut ann, RULE).await;
    let set_line = "set Impulse conditional=false always=false track=true: gamerule";
    told(&mut ann, &mut heard, set_line).await;
    let ran = told(&mut ann, &mut heard, "ran ").await;
    assert!(
        ran.starts_with("ran 3: ") && ran.contains("random_tick_speed"),
        "{ran}"
    );
    // The comparator reads the success count.
    let lit = state_of("comparator[facing=west,powered=true]");
    ann.until(|p| p.client.block_at(2, 63, 2) == lit).await;
    // The screen shows the last output.
    open(&mut ann, 3, |d| {
        d.get("LastOutput").is_some() && d.get("SuccessCount") == Some(&Nbt::Int(3))
    })
    .await;
    assert_eq!(
        data(&ann).unwrap().get("Command"),
        Some(&Nbt::String(RULE.into()))
    );

    // It runs where the block is, in the block's world.
    set(&mut ann, "setblock ~ ~2 ~ gold_block").await;
    told(&mut ann, &mut heard, "ran 1: ").await;
    let gold = state_of("gold_block");
    ann.until(|p| p.client.block_at(1, 65, 2) == gold).await;
    assert_ne!(bob.client.block_at(4, 63, 4), state_of("diamond_block"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_command_block_does_nothing_without_a_plugin() {
    let lists = Lists::new("command-block-bare");
    let extra = lists.toml() + &world("creative", 0.5, None);
    let instance = scene::start(&extra, "stone").await;
    let mut ann = standing(&instance, "Ann", 300).await;
    scene::block(
        &instance,
        [1, 63, 2],
        "command_block{Command:\"setblock 1 65 2 gold_block\"}",
    );
    let [x, y, z] = AT;
    ann.until(|p| p.client.block_at(x, y, z) == state_of("command_block"))
        .await;

    // The screen gets nothing, a command that is set is not taken, and power does nothing.
    let top = BlockFace::Up;
    ann.client.use_item_on(AT, top, 1).await.unwrap();
    set(&mut ann, "setblock 1 65 2 gold_block").await;
    scene::block(&instance, [0, 63, 2], "redstone_block");
    let gold = state_of("gold_block");
    ann.stays(1000, |p| {
        data(p).is_none() && p.client.block_at(1, 65, 2) != gold
    })
    .await;
    instance.shutdown().await;
}

/// Where a rail lies.
const RAIL: [i32; 3] = [3, 63, 2];

#[tokio::test]
async fn a_plugin_runs_the_command_that_an_operator_sets_on_a_command_block_minecart() {
    let lists = Lists::new("command-cart");
    let dir = scene::add(plugins::package_of("orewyn_test_command_blocks"));
    let (instance, mut ann, _bob) = started(&lists, &dir).await;
    scene::block(&instance, [3, 63, 2], "detector_rail");
    let rail = state_of("detector_rail");
    let [x, y, z] = RAIL;
    ann.until(|p| p.client.block_at(x, y, z) == rail).await;
    let held = item("command_block_minecart");
    ann.client.set_creative_slot(36, held).await.unwrap();
    ann.client
        .use_item_on(RAIL, BlockFace::Up, 1)
        .await
        .unwrap();
    let got = others_until(&mut ann.client, |got| !spawned(got).is_empty()).await;
    let cart = spawned(&got)[0].0;

    let packet = SetCommandMinecart {
        entity: VarInt(cart),
        command: "setblock ~ ~2 ~ gold_block".try_into().unwrap(),
        track_output: true,
    };
    ann.client.send_packet(&packet).await.unwrap();
    let mut heard = Vec::new();
    told(&mut ann, &mut heard, "set cart track=true: setblock").await;
    told(&mut ann, &mut heard, "ran 1: ").await;
    let gold = state_of("gold_block");
    ann.until(|p| p.client.block_at(3, 65, 2) == gold).await;

    // The clients of the cart are told its command and last output, which its screen shows.
    let command = EntityDataValue::String {
        value: "setblock ~ ~2 ~ gold_block".try_into().unwrap(),
    };
    ann.until(|p| {
        let shown = p.client.entities().find(|e| e.metadata.contains_key(&13));
        shown.is_some_and(|e| {
            let output = matches!(e.metadata.get(&14), Some(EntityDataValue::Component { .. }));
            e.metadata.get(&13) == Some(&command) && output
        })
    })
    .await;
    // A click opens the screen of the client and nothing else.
    ann.client
        .use_entity(cart, InteractionHand::MainHand)
        .await
        .unwrap();
    instance.shutdown().await;
}
