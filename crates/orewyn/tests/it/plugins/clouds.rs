//! `host:entities`: a plugin reads the area effect cloud of a lingering potion, shrinks it
//! and takes it away (issue #3618).

use super::made::run;
use crate::common;
use crate::potions::{hold, throw};

use common::building::{HOTBAR, joined, start_plugins, world};
use common::plugins;
use common::worlds::{entity_kind, others_until};
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::Other;

#[tokio::test]
async fn a_client_sees_a_cloud_shrink_and_go_after_a_plugins_call() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_entities");
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    hold(&instance, &mut ann, HOTBAR, "lingering_potion", "swiftness").await;
    // Looks down, so that the potion bursts at her feet.
    throw(&mut ann, (0.0, 90.0)).await;
    let cloud = entity_kind("area_effect_cloud");
    let spawned = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == cloud => Some(*id),
            _ => None,
        })
    };
    let got = others_until(&mut bob, |got| spawned(got).is_some()).await;
    let id = spawned(&got).unwrap_or_else(|| panic!("no cloud: {got:?}"));
    // Out of the cloud, which would shrink with each use.
    ann.move_to(6.5, 63.0, 6.5).await.unwrap();

    let said = run(&mut ann, "clouds list", "listed").await;
    let want = "cloud radius_above_2=true lasting=true breath=false";
    assert_eq!(said, [want, "listed"]);

    let said = run(&mut ann, "clouds shrink", "resized").await;
    assert_eq!(said.last().unwrap(), "resized, refused true");
    let shrunk = |got: &[Other]| {
        got.iter().any(|o| {
            matches!(o, Other::Described { id: of, values } if *of == id
                && values.iter().any(|(index, value)| *index == 8 && matches!(value,
                    EntityDataValue::Float { value } if *value > 1.0 && *value <= 1.5)))
        })
    };
    let got = others_until(&mut bob, shrunk).await;
    assert!(shrunk(&got), "{got:?}");

    run(&mut ann, "clouds end", "resized").await;
    let gone = |got: &[Other]| {
        got.iter()
            .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)))
    };
    let got = others_until(&mut bob, gone).await;
    assert!(gone(&got), "{got:?}");
    assert_eq!(run(&mut ann, "clouds list", "listed").await, ["listed"]);
    instance.shutdown().await;
}
