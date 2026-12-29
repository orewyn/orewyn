//! The number providers of vanilla and of a data pack, with the values that the Java server
//! 26.4.1 gives for `compute`.

use std::sync::Arc;

use orewyn::vanilla::loot::Book;
use orewyn_datapack::{Content, Lists, Packs};
use orewyn_shared::world::loot::{AskedLoot, AskedMob, AskedScores, NumberBook};

use super::put;
use crate::common;
use common::folders::pack_meta;

/// The `int` providers, and `None` where the command fails.
const INTS: &[(&str, Option<i32>)] = &[
    (r#"{"type":"add","inputs":[2147483647,1]}"#, None),
    (r#"{"type":"add","inputs":[1,2,3]}"#, Some(6)),
    (r#"{"type":"sub","left":-2147483648,"right":1}"#, None),
    (r#"{"type":"mul","inputs":[65536,65536]}"#, None),
    (r#"{"type":"div","left":-7,"right":2}"#, Some(-3)),
    (r#"{"type":"div","left":1,"right":0}"#, None),
    (r#"{"type":"floor_div","left":-7,"right":2}"#, Some(-4)),
    (r#"{"type":"mod","left":-7,"right":2}"#, Some(-1)),
    (r#"{"type":"mod","left":-2147483648,"right":-1}"#, Some(0)),
    (r#"{"type":"floor_mod","left":-7,"right":2}"#, Some(1)),
    (r#"{"type":"floor_mod","left":7,"right":-2}"#, Some(-1)),
    (r#"{"type":"pow","base":3,"exponent":4}"#, Some(81)),
    (r#"{"type":"pow","base":1,"exponent":-3}"#, None),
    (r#"{"type":"pow","base":0,"exponent":0}"#, None),
    (r#"{"type":"avg","inputs":[-3,-4]}"#, Some(-3)),
    (r#"{"type":"min","inputs":[4,-9]}"#, Some(-9)),
    (r#"{"type":"max","inputs":7}"#, Some(7)),
    (r#"{"type":"negate","input":-2147483648}"#, None),
    (r#"{"type":"abs","input":-5}"#, Some(5)),
    (r#"{"type":"from_float","input":-2.7}"#, Some(-2)),
    (r#"{"type":"from_float","input":3000000000.0}"#, None),
    ("minecraft:brewing/uses_default", Some(20)),
    ("minecraft:cooking/time_dried_kelp_block", Some(4001)),
    ("t:seven", Some(7)),
];

const FLOATS: &[(&str, Option<f32>)] = &[
    (r#"{"type":"round","input":-2.5}"#, Some(-2.0)),
    (r#"{"type":"round","input":2.5}"#, Some(3.0)),
    (r#"{"type":"round","input":0.49999997}"#, Some(0.0)),
    (r#"{"type":"ceil","input":-0.5}"#, Some(0.0)),
    (r#"{"type":"floor","input":-0.5}"#, Some(-1.0)),
    (r#"{"type":"truncate","input":-2.7}"#, Some(-2.0)),
    (r#"{"type":"sin","input":1.0}"#, Some(0.841_451_4)),
    (r#"{"type":"cos","input":1.0}"#, Some(0.540_332_85)),
    (r#"{"type":"sqrt","input":-1.0}"#, None),
    (
        r#"{"type":"sqrt","input":2.0}"#,
        Some(std::f32::consts::SQRT_2),
    ),
    (r#"{"type":"length","inputs":[3.0,4.0]}"#, Some(5.0)),
    (r#"{"type":"mod","left":7.5,"right":-2.0}"#, Some(1.5)),
    (r#"{"type":"mod","left":1.0,"right":0.0}"#, None),
    (r#"{"type":"div","left":1.0,"right":0.0}"#, None),
    (r#"{"type":"pow","base":0.0,"exponent":0.0}"#, None),
    (r#"{"type":"avg","inputs":[1.0,2.0]}"#, Some(1.5)),
    (r#"{"type":"mul","inputs":[0.1,0.2]}"#, Some(0.020_000_001)),
    (
        r#"{"type":"min","inputs":[1.0,{"type":"sqrt","input":-1.0}]}"#,
        None,
    ),
    (
        r#"{"type":"from_int","input":16777217}"#,
        Some(16_777_216.0),
    ),
    (
        r#"{"type":"sub","left":0.3,"right":0.1}"#,
        Some(0.200_000_02),
    ),
    ("minecraft:cooking/speed_default", Some(1.0)),
];

fn book() -> (tempfile::TempDir, Book) {
    let dir = tempfile::tempdir().unwrap();
    pack_meta(dir.path(), "p");
    let seven = r#"{"type": "minecraft:add", "inputs": [3, 4]}"#;
    put(dir.path(), "t/context_int_provider/seven.json", seven);
    let data = common::vanilla::dir();
    let format = orewyn::version::DATA_PACK_FORMAT;
    let packs = Packs::open(&dir.path().join("datapacks"), &Lists::default(), format);
    let content = Content::load(&data, &packs, &|_, _| true).unwrap();
    (dir, Book::new(data).with_content(Arc::new(content)))
}

/// A context without any fact.
fn asked(provider: &str) -> AskedLoot<'_> {
    AskedLoot {
        table: provider,
        world: "orewyn:world",
        world_seed: 1,
        plugin: "test",
        seed: 7,
        block: None,
        tool: None,
        mob: None,
        killer: None,
        direct: None,
        damage: None,
        by_player: false,
        luck: 0.0,
        explosion_radius: None,
        biome: None,
        around: &[],
    }
}

fn scores() -> AskedScores<'static> {
    AskedScores {
        holder: Some("Ann"),
        read: &|holder, objective| (holder == "Ann" && objective == "points").then_some(41),
    }
}

#[test]
fn every_provider_gives_what_vanilla_gives() {
    let (_dir, book) = book();
    for &(provider, want) in INTS {
        let got = book.int(asked(provider), scores());
        assert_eq!(got.clone().ok(), want, "{provider}: {got:?}");
    }
    for &(provider, want) in FLOATS {
        let got = book.float(asked(provider), scores());
        let bits = got.clone().ok().map(f32::to_bits);
        assert_eq!(bits, want.map(f32::to_bits), "{provider}: {got:?}");
    }
}

#[test]
fn a_block_and_an_entity_change_what_a_provider_gives() {
    let (_dir, book) = book();
    for (block, want) in [
        ("minecraft:furnace", 1600),
        ("minecraft:blast_furnace", 800),
    ] {
        let lit = [("facing", "north"), ("lit", "false")];
        let loot = AskedLoot {
            block: Some((block, &lit)),
            ..asked("minecraft:cooking/time_coal")
        };
        assert_eq!(book.int(loot, scores()), Ok(want), "{block}");
    }
    let pig = r#"{"type":"conditional","condition":{"type":"entity_properties",
        "entity":"target_entity","predicate":{"minecraft:entity_type":"minecraft:pig"}},
        "on_true":5,"on_false":6}"#;
    let mob = AskedMob {
        entity: "minecraft:pig",
        on_fire: false,
        sheared: false,
        color: None,
        size: None,
    };
    let loot = AskedLoot {
        mob: Some(mob),
        ..asked(pig)
    };
    assert_eq!(book.int(loot, scores()), Ok(5));
    assert_eq!(book.int(asked(pig), scores()), Ok(6));
}

#[test]
fn a_score_is_read_and_a_provider_that_cannot_be_read_says_why() {
    let (_dir, book) = book();
    let score = r#"{"type":"score","target":"this","score":"points","fallback":2}"#;
    assert_eq!(book.int(asked(score), scores()), Ok(41));
    let other = r#"{"type":"score","target":{"type":"fixed","name":"Bob"},"score":"points"}"#;
    assert_eq!(book.int(asked(other), scores()), Ok(0));
    let storage = r#"{"type":"storage","storage":"t:s","path":"a"}"#;
    for (provider, why) in [("t:none", "unknown"), (storage, "minecraft:storage")] {
        let got = book.int(asked(provider), scores()).unwrap_err();
        assert!(got.contains(why), "{got}");
    }
}
