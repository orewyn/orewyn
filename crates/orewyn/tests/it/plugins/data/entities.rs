//! The values on entities of plugins (ADR-0447).

use super::{ALL, say, start};
use crate::common::clock::hurry;

fn stored_on_entity(open: i64) -> String {
    format!("entity [{ALL}] open Some({open})")
}

#[tokio::test]
async fn values_of_an_entity_move_with_it_over_a_restart_and_go_with_it() {
    hurry();
    let save = tempfile::tempdir().unwrap();
    let world = save.path().join("world");
    let (instance, mut ann, _dir) = start(&world).await;
    // Spawned and written in one call.
    assert_eq!(say(&mut ann, "espawn").await, "");
    assert_eq!(say(&mut ann, "eread").await, stored_on_entity(1));
    say(&mut ann, "emove").await;
    assert_eq!(say(&mut ann, "eread").await, stored_on_entity(1));
    drop(ann);
    instance.shutdown().await;

    let (instance, mut ann, _dir) = start(&world).await;
    assert_eq!(say(&mut ann, "eread").await, stored_on_entity(1));
    say(&mut ann, "egone").await;
    assert_eq!(
        say(&mut ann, "eread").await,
        "no entity 1 of test:data in this world"
    );
    // A new entity with the number starts empty.
    say(&mut ann, "enew").await;
    assert_eq!(say(&mut ann, "eread").await, "entity [] open None");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_entity_keeps_its_values_from_other_plugins_and_has_a_limit() {
    hurry();
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    say(&mut ann, "espawn").await;
    let refused = |key| format!("`test:data/{key}` belongs to test:data, which does not share it");
    assert_eq!(
        say(&mut ann, "etry").await,
        format!(
            "{} | {} | ok | Some(Text(\"Ann\")) | no entity 1 of test:other in this world | \
             an entity of no plugin has no number: name it by its UUID",
            refused("int"),
            refused("open")
        )
    );
    assert_eq!(say(&mut ann, "eread").await, stored_on_entity(2));
    assert_eq!(
        say(&mut ann, "ebig").await,
        "a world, chunk, block, player or entity holds at most 32768 bytes"
    );
    instance.shutdown().await;
}
