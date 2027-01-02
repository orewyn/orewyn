//! Finishing a food or a drink earns the advancements of `consume_item` (issue #3724).

use crate::common::folders::vanilla_advancements;

use orewyn::protocol::generated::types::InteractionHand;

use super::Told;
use crate::common::answers::up_to_now;
use crate::common::building::{joined, world};
use crate::common::scene;

#[tokio::test]
async fn eating_and_drinking_earn_their_advancements() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = scene::start(&world("creative", 0.5, Some(&folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut told = Told::default();

    // Creative keeps what it eats, so each has its own hotbar slot.
    for (sequence, slot, item) in [(1, 0, "apple"), (2, 1, "honey_bottle")] {
        scene::give(&instance, "Ann", item, 1);
        up_to_now(&instance, &mut ann).await;
        ann.select_slot(slot).await.unwrap();
        ann.use_item(InteractionHand::MainHand, (0.0, 0.0), sequence)
            .await
            .unwrap();
        told.hear(&mut ann, "husbandry/balanced_diet", item).await;
    }
    assert!(told.has("husbandry/root", "consumed_item"));
    instance.shutdown().await;
}
