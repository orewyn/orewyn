//! `/clear` with an item predicate, over the item tags of a data pack.

use crate::common;
use crate::common::scene;
use crate::common::scene::start;

use common::building::world;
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
        scene::stack(&instance, "Ann", given);
    }
    ann.until(|a| a.own.at(38) == some("gravel", 4)).await;

    instance.command("clear Ann #test:junk 5");
    ann.until(|a| a.own.at(38) == some("gravel", 2)).await;
    assert_eq!(ann.own.at(36), None);
    assert_eq!(ann.own.at(37), some("stone", 2));

    instance.command("clear Ann #test:junk");
    ann.until(|a| a.own.at(38).is_none()).await;
    assert_eq!(ann.own.at(37), some("stone", 2));
    instance.shutdown().await;
}
