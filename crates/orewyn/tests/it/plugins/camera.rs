//! A plugin gives a spectator the view through an entity, and takes it away
//! (`host:clients/manage`).

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::common::building::{joined, start_plugins};
use crate::common::clients::only;
use crate::common::worlds::seen;
use crate::mobs_hurt::{config, next, spawned};
use crate::spectator::cameras;

const STAND: &str = "@e[type=armor_stand]";

/// The views that `ann` gets after `line`.
async fn after(instance: &Instance, ann: &mut TestClient, line: &str) -> Vec<i32> {
    instance.command(line);
    cameras(&seen(ann, 600).await)
}

#[tokio::test]
async fn a_spectator_views_through_the_entity_that_a_plugin_names() {
    let instance = start_plugins(&only("test:commands"), &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon armor_stand 2.5 63 0.5");
    let got = next(&mut ann, |s| !spawned(s, "armor_stand").is_empty()).await;
    let stand = spawned(&got, "armor_stand")[0];

    // A player in survival keeps its own view.
    let view = format!("view Ann {STAND}");
    assert!(after(&instance, &mut ann, &view).await.is_empty());

    // The mode and the view of one tick apply in that order.
    let watch = format!("watch Ann {STAND}");
    assert_eq!(after(&instance, &mut ann, &watch).await, [stand]);
    let back = after(&instance, &mut ann, "unview Ann").await;
    assert_eq!(back.len(), 1, "{back:?}");
    let own = back[0];
    assert_ne!(own, stand);
    assert!(after(&instance, &mut ann, "unview Ann").await.is_empty());

    // Its own UUID gives the view back too.
    assert_eq!(after(&instance, &mut ann, &view).await, [stand]);
    assert_eq!(after(&instance, &mut ann, "view Ann Ann").await, [own]);
    instance.shutdown().await;
}
