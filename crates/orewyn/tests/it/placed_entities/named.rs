//! A frame and a painting of a renamed item show their name, and stay under it over a restart
//! (issues #3210 and #3178).

use orewyn::tools::testclient::protocol::generated::types::{BlockFace, EntityDataValue};

use super::shown;
use super::stands::drops_named;
use crate::common::building::{item, joined, world};
use crate::common::inventory::Player;
use crate::common::scene;
use crate::common::worlds::watch;

const HUNG: [(i32, &str, &str); 2] = [(0, "item_frame", "Post"), (1, "painting", "Pole")];

#[tokio::test]
async fn a_named_frame_and_painting_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = scene::start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    for (x, kind, name) in HUNG {
        scene::block(&instance, [x, 63, 2], "stone");
        let named = format!("{kind}[custom_name=\"{name}\"]");
        scene::give(&instance, "Ann", &named, 1);
        ann.until(|a| a.own.total(item(kind)) == 1).await;
        ann.client
            .use_item_on([x, 63, 2], BlockFace::North, 1)
            .await
            .unwrap();
        ann.until(|a| a.own.total(item(kind)) == 0).await;
    }
    let before = shown(&mut ann.client, 2).await;
    for (entity, (_, kind, name)) in before.iter().zip(HUNG) {
        let told = entity.metadata.get(&2);
        assert!(
            matches!(told, Some(EntityDataValue::OptionalComponent { value: Some(text) })
                if format!("{text:?}").contains(name)),
            "{kind}: {entity:?}"
        );
    }
    drop(ann);
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    assert_eq!(shown(&mut ann, 2).await, before);
    // What holds them goes: each leaves its item, under its name.
    for (x, ..) in HUNG {
        scene::block(&instance, [x, 63, 2], "air");
    }
    let got = watch(&instance, &mut ann, |got| {
        HUNG.iter().all(|&(.., name)| drops_named(got, name))
    })
    .await;
    for (.., name) in HUNG {
        assert!(drops_named(&got, name), "{name}: {got:?}");
    }
    instance.shutdown().await;
}
