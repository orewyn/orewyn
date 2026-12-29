//! `/clear` with an item predicate, over the item tags of a data pack.

use crate::common;

use common::building::{start, world};
use common::folders::pack_meta;
use common::inventory::some;

use super::{join, put};

#[tokio::test]
async fn clear_takes_the_items_of_a_tag_and_no_other() {
    let folder = tempfile::tempdir().unwrap();
    pack_meta(folder.path(), "p");
    let junk = r#"{"values": ["minecraft:dirt", "minecraft:gravel"]}"#;
    put(folder.path(), "test/tags/item/junk.json", junk);
    let config = world("survival", 0.5, Some(folder.path()));
    let instance = start(&config, "stone").await;
    let (mut ann, _) = join(&instance).await;
    for given in ["dirt 3", "stone 2", "gravel 4"] {
        instance.command(&format!("give Ann {given}"));
    }
    ann.wait(400).await;
    assert_eq!(ann.own.at(36), some("dirt", 3));

    instance.command("clear Ann #test:junk 5");
    ann.wait(400).await;
    assert_eq!(ann.own.at(36), None);
    assert_eq!(ann.own.at(37), some("stone", 2));
    assert_eq!(ann.own.at(38), some("gravel", 2));

    instance.command("clear Ann #test:junk");
    ann.wait(400).await;
    assert_eq!(ann.own.at(37), some("stone", 2));
    assert_eq!(ann.own.at(38), None);
    instance.shutdown().await;
}
