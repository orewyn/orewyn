//! Each use of an item over time raises `using_item` (issue #3758).

use orewyn::protocol::generated::types::InteractionHand;
use serde_json::json;

use super::shots::{has_of_pack, pack};
use crate::common::answers::up_to_now;
use crate::common::building::{joined, world};
use crate::common::scene;
use crate::common::worlds::seen;

#[tokio::test]
async fn eating_drawing_and_blocking_raise_using_item() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let items = ["apple", "bow", "shield"];
    let criteria = items.map(|item| {
        let conditions = json!({ "item": { "items": format!("minecraft:{item}") } });
        (item, "using_item", conditions)
    });
    pack(&folder, &criteria);
    let instance = scene::start(&world("creative", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;

    // Each has its own hotbar slot, and a switch ends the use before.
    for (sequence, slot, item) in [(1, 0, "apple"), (2, 1, "bow"), (3, 2, "shield")] {
        scene::give(&instance, "Ann", item, 1);
        up_to_now(&instance, &mut ann).await;
        ann.select_slot(slot).await.unwrap();
        up_to_now(&instance, &mut ann).await;
        seen(&mut ann, 200).await;
        ann.use_item(InteractionHand::MainHand, (0.0, 0.0), sequence)
            .await
            .unwrap();
        seen(&mut ann, 500).await;
    }
    drop(ann);
    instance.shutdown().await;

    for item in items {
        assert!(has_of_pack(&folder, item), "{item}");
    }
}
