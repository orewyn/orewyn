//! `/give` with item components: `name[component=value,!component]`.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::tools::testclient::Seen;

use crate::common::building::{joined, start, world};
use crate::common::inventory::{Player, some};
use crate::common::lists::{Lists, run};
use crate::common::worlds::message;
use orewyn::tools::testclient::Stack;

pub(crate) fn components(player: &Player, slot: usize) -> String {
    let found = player.own.components.iter().find(|c| c.0 == slot);
    found.map(|c| c.1.clone()).unwrap_or_default()
}

#[tokio::test]
async fn give_takes_item_components() {
    let lists = Lists::new("give-components");
    let config = format!("{}{}", lists.toml(), world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);

    // A command of a player, with spaces inside the brackets and a count after them.
    let book = r#"written_book[written_book_content={title:"A b", author:"c",
        pages:["one, two] three"]}, !minecraft:rarity]"#;
    ann.client
        .command(&format!("give @s {} 2", book.replace('\n', "")))
        .await
        .unwrap();
    ann.until(|a| a.own.at(36) == some("written_book", 2)).await;
    let shown = components(&ann, 36);
    for part in ["WrittenBookContent", "A b", "one, two] three"] {
        assert!(shown.contains(part), "{part}: {shown}");
    }

    instance.command("give Ann diamond_sword[enchantments={sharpness:5},damage=7]");
    let worn = some("diamond_sword", 1).map(|s| Stack { damage: 7, ..s });
    ann.until(|a| a.own.at(37) == worn).await;
    let shown = components(&ann, 37);
    assert!(shown.contains("Enchantments"), "{shown}");

    for (given, answer) in [
        (
            "stick[no_such=1]",
            "Unknown item component 'minecraft:no_such'",
        ),
        (
            "stick[!no_such]",
            "Unknown item component 'minecraft:no_such'",
        ),
        (
            "stick[creative_slot_lock={}]",
            "Unknown item component 'minecraft:creative_slot_lock'",
        ),
        ("stick[rarity=5]", "Malformed 'minecraft:rarity' component"),
        (
            "stick[rarity]",
            "Expected a value for item component 'rarity'",
        ),
        (
            "stick[rarity=epic",
            "Expected ']' after the item components",
        ),
        (
            "stick[rarity=epic,minecraft:rarity=rare]",
            "Item component 'minecraft:rarity' was repeated, but only one value can be specified",
        ),
    ] {
        let got: Vec<Seen> = run(&mut ann.client, &format!("give @s {given}")).await;
        assert_eq!(got, [message(answer)], "{given}");
    }
    instance.shutdown().await;
}
