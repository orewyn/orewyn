//! A frame takes the `entity_data` of its item, as a stand does, but hangs where it was put
//! (issue #3629).

use orewyn::tools::testclient::protocol::generated::types::{BlockFace, EntityDataValue};

use super::shown;
use crate::common::building::{item, joined, world};
use crate::common::inventory::Player;
use crate::common::scene;

/// The bit of the entity flags of an invisible entity.
const INVISIBLE: EntityDataValue = EntityDataValue::Byte { value: 0x20 };

#[tokio::test]
async fn a_frame_takes_the_data_of_its_item_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = scene::start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    // The data of another type of entity is not the frame's.
    let given = [
        (0, "item_frame", "item_frame"),
        (1, "glow_item_frame", "armor_stand"),
    ];
    for (x, kind, of) in given {
        scene::block(&instance, [x, 63, 2], "stone");
        let data = format!(
            "{kind}[entity_data={{id:\"minecraft:{of}\",Invisible:1b,\
             block_pos:[I;9,63,9],Facing:1b}}]"
        );
        scene::give(&instance, "Ann", &data, 1);
        ann.until(|a| a.own.total(item(kind)) == 1).await;
        ann.client
            .use_item_on([x, 63, 2], BlockFace::North, 1)
            .await
            .unwrap();
        ann.until(|a| a.own.total(item(kind)) == 0).await;
    }
    let before = shown(&mut ann.client, 2).await;
    // `shown` orders them by kind: the glow frame is the first.
    let (glow, frame) = (&before[0], &before[1]);
    assert_eq!(frame.metadata.get(&0), Some(&INVISIBLE), "{frame:?}");
    assert_ne!(glow.metadata.get(&0), Some(&INVISIBLE), "{glow:?}");
    // Where it was clicked, not at the `block_pos` of the data.
    assert_eq!(frame.position, (0.0, 63.0, 1.0), "{frame:?}");
    let north = EntityDataValue::Direction {
        value: BlockFace::North,
    };
    assert_eq!(frame.metadata.get(&8), Some(&north), "{frame:?}");
    drop(ann);
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    assert_eq!(shown(&mut ann, 2).await, before);
    instance.shutdown().await;
}
