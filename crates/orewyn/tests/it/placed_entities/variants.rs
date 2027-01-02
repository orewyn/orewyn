//! A painting item with `painting/variant` hangs that variant, or nothing where it does not
//! fit (issue #3146). The variant of its `entity_data` counts too (issue #3629).

use orewyn::tools::testclient::Configured;
use orewyn::tools::testclient::protocol::IdOr;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, EntityDataValue};

use super::shown;
use crate::common::building::{item, world};
use crate::common::folders::pack_meta;
use crate::common::inventory::Player;
use crate::common::logs;
use crate::common::movement::PATIENCE;
use crate::common::scene;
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
    let instance = scene::start(&world("survival", 0.5, Some(folder.path())), "stone").await;
    let (mut ann, seen) = join(&instance).await;
    let arrived = ann.client.wait_for_chunks(25, PATIENCE).await.unwrap();
    assert!(arrived, "{:#?}", logs::lines());
    scene::fill(&instance, [-3, 63, 3], [2, 65, 3], "stone");

    // The wall is three blocks high, so the four of `pointer` do not fit.
    give(&instance, &mut ann, &named("minecraft:pointer")).await;
    ann.use_side([0, 63, 3], BlockFace::North, 0.5).await;
    shown(&mut ann.client, 0).await;
    assert_eq!(ann.own.total(item("painting")), 1);
    scene::clear(&instance, "Ann");
    // The next painting is not the one that did not fit.
    ann.until(|a| a.own.total(item("painting")) == 0).await;

    // One that no random pick has, one smaller than what fits, and one of the data pack.
    let hung = [
        ("minecraft:earth", [1, 63, 3]),
        ("minecraft:kebab", [-2, 63, 3]),
        ("t:added", [2, 65, 3]),
    ];
    for (n, (name, at)) in hung.into_iter().enumerate() {
        give(&instance, &mut ann, &named(name)).await;
        ann.use_side(at, BlockFace::North, 0.5).await;
        ann.until(|a| a.own.total(item("painting")) == 0).await;
        let all = shown(&mut ann.client, n + 1).await;
        let wanted = variant(&seen, name);
        assert!(
            all.iter().any(|e| e.metadata.get(&9) == Some(&wanted)),
            "{name}: {all:#?}"
        );
    }

    // Its `entity_data` names over its `painting/variant`.
    let both = format!(
        "{},entity_data={{id:\"minecraft:painting\",variant:\"minecraft:wind\"}}",
        "painting/variant=\"minecraft:kebab\""
    );
    give(&instance, &mut ann, &both).await;
    ann.use_side([-2, 64, 3], BlockFace::North, 0.5).await;
    ann.until(|a| a.own.total(item("painting")) == 0).await;
    let all = shown(&mut ann.client, 4).await;
    let wanted = variant(&seen, "minecraft:wind");
    assert!(
        all.iter().any(|e| e.metadata.get(&9) == Some(&wanted)),
        "{all:#?}"
    );
    instance.shutdown().await;
}

/// The component that names the variant of a painting item.
fn named(variant: &str) -> String {
    format!("painting/variant=\"{variant}\"")
}

async fn give(instance: &orewyn::instance::Instance, ann: &mut Player, components: &str) {
    let painting = format!("painting[{components}]");
    scene::give(instance, "Ann", &painting, 1);
    ann.until(|a| a.own.total(item("painting")) == 1).await;
}
