//! The texts that a creative client puts on items, which a plugin checks first.

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    DataComponent, FilterableText, FilterableTitle, WrittenBookContent,
};
use orewyn::tools::testclient::protocol::{TextComponent, VarInt};

use super::{FAIL, SEE, STOP, answered, start, told};
use crate::common::building::{HOTBAR, item, joined};
use crate::common::inventory::{Player, some};
use crate::common::plugins;

/// The first hotbar slot and the one after it, as the client numbers them.
const FIRST: usize = 36;
const SECOND: i16 = HOTBAR + 1;

/// A creative player on an instance with only the plugin `id`.
async fn creative(id: &str) -> (Instance, Player, plugins::Dir) {
    let (instance, dir) = start(id, "creative", None).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    answered(&mut ann).await;
    (instance, ann, dir)
}

pub(super) fn named(name: &str) -> Vec<DataComponent> {
    vec![DataComponent::CustomName {
        value: TextComponent::plain(name),
    }]
}

fn book() -> Vec<DataComponent> {
    let value = WrittenBookContent {
        title: FilterableTitle {
            raw: String::from("Title").try_into().unwrap(),
            filtered: None,
        },
        author: String::from("Author").try_into().unwrap(),
        generation: VarInt(0),
        pages: vec![FilterableText {
            raw: TextComponent::plain("Page"),
            filtered: None,
        }]
        .try_into()
        .unwrap(),
        resolved: false,
    };
    vec![DataComponent::WrittenBookContent { value }]
}

/// Puts a stack into a slot, or drops it with slot -1.
pub(super) async fn put(ann: &mut Player, slot: i16, name: &str, components: Vec<DataComponent>) {
    // Forgotten, so that only an inventory that is sent again shows.
    ann.own.size = 0;
    ann.client
        .set_creative_stack(slot, item(name), 1, components)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_plugin_hears_the_texts_of_a_named_item_and_a_book() {
    let (instance, mut ann, _dir) = creative(SEE).await;
    let cases = [
        (HOTBAR, "stick", named("rude"), "put rude"),
        (SECOND, "written_book", book(), "put Author|Page|Title"),
        (-1, "diamond", named("thrown"), "drop thrown"),
    ];
    for (slot, name, components, message) in cases {
        put(&mut ann, slot, name, components).await;
        let said = told(&mut ann, |_, said| !said.is_empty()).await;
        assert_eq!(said, [message]);
    }
    // A builder's stack has no text, and a move asks nobody: the client empties one slot
    // and fills another.
    put(&mut ann, HOTBAR + 2, "stone", Vec::new()).await;
    ann.client.set_creative_slot(HOTBAR, -1).await.unwrap();
    put(&mut ann, HOTBAR + 3, "stick", named("rude")).await;
    assert_eq!(answered(&mut ann).await, Vec::<String>::new());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_refused_or_unchecked_text_leaves_the_slot_as_it_was() {
    for id in [STOP, FAIL] {
        let (instance, mut ann, _dir) = creative(id).await;
        for (name, components) in [("stick", named("rude")), ("written_book", book())] {
            put(&mut ann, HOTBAR, name, components).await;
            ann.until(|p| p.own.size > 0).await;
            assert_eq!(ann.own.at(FIRST), None, "{id}: {name}");
        }
        put(&mut ann, HOTBAR, "stone", Vec::new()).await;
        answered(&mut ann).await;
        put(&mut ann, HOTBAR, "stick", named("rude")).await;
        ann.until(|p| p.own.size > 0).await;
        assert_eq!(ann.own.at(FIRST), some("stone", 1), "{id}");
        instance.shutdown().await;
    }
}
