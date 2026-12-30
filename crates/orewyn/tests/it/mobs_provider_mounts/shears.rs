//! Shears take the saddle and the armour off a mount, as the `equippable` component of each
//! allows.

use orewyn::tools::testclient::Other;

use crate::common::building::{HOTBAR, item};
use crate::common::farm::{Farm, Used, farm_on, has};
use crate::common::mobs::dropped;
use crate::common::plugins;

/// The inventory slot of the first hotbar slot.
const HELD: usize = HOTBAR as usize;

/// A tamed horse of `test:herd` that wears `equipment`, with shears in Ann's hand in survival.
async fn horse(equipment: &str) -> Farm {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"survival\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let data = format!("{{Tame:1b,equipment:{{{equipment}}}}}");
    Box::pin(farm_on(instance, "horse", &data, "shears")).await
}

/// How worn the shears in Ann's hand are.
fn wear(used: &Used) -> i32 {
    let shears = used.screen.as_ref().and_then(|s| s.at(HELD));
    shears.map_or(0, |s| s.damage)
}

fn took(used: &Used, name: &str, sound: &str, damage: i32) {
    assert_eq!(dropped(&used.got), [item(name)], "{used:?}");
    let heard = format!("Neutral minecraft:{sound}");
    assert!(has(&used.heard, &heard), "{used:?}");
    assert_eq!(wear(used), damage, "{used:?}");
}

#[tokio::test]
async fn shears_take_the_armor_and_then_the_saddle_off_a_horse() {
    let mut farm =
        horse("body:{id:\"minecraft:diamond_horse_armor\"},saddle:{id:\"minecraft:saddle\"}").await;
    let used = farm.click().await;
    let sound = "item.horse_armor.unequip";
    took(&used, "diamond_horse_armor", sound, 1);
    let used = farm.click().await;
    took(&used, "saddle", "item.saddle.unequip", 2);
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shears_leave_a_saddle_that_has_the_curse_of_binding() {
    let saddle = "saddle:{id:\"minecraft:saddle\",components:{\"minecraft:enchantments\":\
                  {\"minecraft:binding_curse\":1}}}";
    let mut farm = horse(saddle).await;
    let used = farm.click().await;
    assert_eq!(dropped(&used.got), Vec::<i32>::new(), "{used:?}");
    assert_eq!(wear(&used), 0, "{used:?}");
    let bare = |o: &Other| matches!(o, Other::Equipped { .. });
    assert!(!used.got.iter().any(bare), "{used:?}");
    assert!(
        !has(&used.heard, "Neutral minecraft:item.saddle.unequip"),
        "{used:?}"
    );
    farm.instance.shutdown().await;
}
