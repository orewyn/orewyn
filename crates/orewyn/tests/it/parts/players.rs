//! What players no longer get from the core: the vanilla recipes.

use crate::common;
use common::building::{joined, start, world};
use common::inventory::{Player, some};

#[tokio::test]
async fn with_no_plugin_a_log_in_the_grid_makes_nothing() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann oak_log");
    ann.until(|p| p.own.at(36).is_some()).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(1) == some("oak_log", 1)).await;
    ann.stays(800, |p| {
        p.own.at(1) == some("oak_log", 1) && p.own.at(0).is_none()
    })
    .await;
    instance.shutdown().await;
}
