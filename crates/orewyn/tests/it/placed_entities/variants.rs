//! A painting item with `painting/variant` hangs that variant, or nothing where it does not
//! fit (issue #3146).

use orewyn::tools::testclient::Configured;
use orewyn::tools::testclient::protocol::IdOr;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, EntityDataValue};

use super::shown;
use crate::common::building::{item, start, world};
use crate::common::folders::pack_meta;
use crate::common::inventory::Player;
use crate::common::logs;
use crate::common::movement::PATIENCE;
use crate::pack_content::{join, put};

/// The data of the metadata that tells the variant of the entry `name`.
fn variant(seen: &Configured, name: &str) -> EntityDataValue {
    let (_, entries) = seen
        .entries
        .iter()
        .find(|(r, _)| r == "minecraft:painting_variant")
        .unwrap();
    let id = entries.iter().position(|(id, _)| id == name).unwrap();
    EntityDataValue::PaintingVariant {
        value: IdOr::Id(i32::try_from(id).unwrap()),
    }
}

#[tokio::test]
async fn a_painting_item_hangs_the_variant_that_it_names() {
    let folder = tempfile::tempdir().unwrap();
    pack_meta(folder.path(), "p");
    let added = r#"{"width": 2, "height": 1, "asset_id": "t:a"}"#;
    put(folder.path(), "t/painting_variant/added.json", added);
    let placeable = r#"{"values": ["t:added"]}"#;
    let tag = "minecraft/tags/painting_variant/placeable.json";
    put(folder.path(), tag, placeable);
    let instance = start(&world("survival", 0.5, Some(folder.path())), "stone").await;
    let (mut ann, seen) = join(&instance).await;
    let arrived = ann.client.wait_for_chunks(25, PATIENCE).await.unwrap();
    assert!(arrived, "{:#?}", logs::lines());
    instance.command("fill -3 63 3 2 65 3 stone");

    // The wall is three blocks high, so the four of `pointer` do not fit.
    give(&instance, &mut ann, "minecraft:pointer").await;
    ann.use_side([0, 63, 3], BlockFace::North, 0.5).await;
    shown(&mut ann.client, 0).await;
    assert_eq!(ann.own.total(item("painting")), 1);
    instance.command("clear Ann");

    // One that no random pick has, one smaller than what fits, and one of the data pack.
    let hung = [
        ("minecraft:earth", [1, 63, 3]),
        ("minecraft:kebab", [-2, 63, 3]),
        ("t:added", [2, 65, 3]),
    ];
    for (n, (name, at)) in hung.into_iter().enumerate() {
        give(&instance, &mut ann, name).await;
        ann.use_side(at, BlockFace::North, 0.5).await;
        ann.until(|a| a.own.total(item("painting")) == 0).await;
        let all = shown(&mut ann.client, n + 1).await;
        let wanted = variant(&seen, name);
        assert!(
            all.iter().any(|e| e.metadata.get(&9) == Some(&wanted)),
            "{name}: {all:#?}"
        );
    }
    instance.shutdown().await;
}

async fn give(instance: &orewyn::instance::Instance, ann: &mut Player, name: &str) {
    instance.command(&format!("give Ann painting[painting/variant=\"{name}\"]"));
    ann.until(|a| a.own.total(item("painting")) == 1).await;
}
