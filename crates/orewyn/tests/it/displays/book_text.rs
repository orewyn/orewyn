//! A written book gets its selectors and scores filled in when it is first opened.

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, InteractionHand};

use crate::common::building::{joined, state_of, stocked, world};
use crate::common::inventory::{Player, some};
use crate::common::lists::Lists;
use crate::common::scene;
use crate::give_components::components;

const LECTERN: [i32; 3] = [1, 63, 1];
const CHEST: [i32; 3] = [-1, 63, 1];

/// An instance of its own lists, where Ann is an operator only if `op`, and Ann.
async fn setup(name: &str, op: bool) -> (Instance, Player, Lists) {
    let lists = Lists::new(name);
    if !op {
        lists.write("ops.json", "[]");
    }
    let world = world("survival", 0.5, None);
    let config = stocked(&format!("{}{world}mobs = \"test:stock\"\n", lists.toml()));
    let instance = scene::start(&config, "stone").await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (instance, ann, lists)
}

/// Puts a written book with these pages into the player's first hotbar slot, out of a
/// chest, as a data pack or a vanilla world can hold one.
async fn give(instance: &Instance, player: &mut Player, pages: &str) {
    let pages = pages.replace('\n', "");
    let content = format!(r#"{{title:"a",author:"b",pages:[{pages}]}}"#);
    let components = format!(r#"{{"minecraft:written_book_content":{content}}}"#);
    let book = format!(r#"Slot:0b,id:"minecraft:written_book",count:1,components:{components}"#);
    scene::block(instance, CHEST, &format!("chest{{Items:[{{{book}}}]}}"));
    let [x, y, z] = CHEST;
    player
        .until(|p| p.client.block_at(x, y, z) != state_of("air"))
        .await;
    player.use_on(CHEST).await;
    player.until(|p| p.open.is_some()).await;
    // The first hotbar slot comes after the 27 of the chest and the 27 above it.
    let window = player.window();
    for slot in [0, 54] {
        player.click(window, slot, 0, ContainerInput::Pickup).await;
        player.wait(500).await;
    }
    player.close().await;
    player
        .until(|p| p.own.at(36) == some("written_book", 1))
        .await;
}

/// Uses the held book and returns the pages of the book that opens.
async fn read(player: &mut Player) -> Vec<String> {
    let hand = InteractionHand::MainHand;
    player.heard.written.clear();
    player.client.use_item(hand, (0.0, 0.0), 99).await.unwrap();
    player.until(|p| !p.heard.written.is_empty()).await;
    // What the first read changes in the book comes with it.
    player.synced().await;
    player.heard.written.pop().unwrap()
}

fn content(player: &Player) -> String {
    components(player, 36)
}

const PAGES: &str = r#"
    {selector:"@s",color:"red",extra:["!"]},
    {score:{name:"@s",objective:"none"},extra:["?"]},
    {translate:"chat.type.text",with:[{selector:"@a"},{text:"hi"}]},
    {selector:"@e[type=cow]",extra:["."]},
    {selector:"@a",separator:["-","-"],extra:[["!","?"]]}
"#;

#[tokio::test]
async fn the_first_read_fills_in_selectors_and_scores_for_the_reader() {
    let (instance, mut ann, _lists) = setup("book-op", true).await;
    give(&instance, &mut ann, PAGES).await;
    assert!(
        content(&ann).contains("resolved: false"),
        "{}",
        content(&ann)
    );

    let pages = read(&mut ann).await;
    assert!(pages[0].starts_with("[red]"), "{pages:?}");
    assert!(pages[0].ends_with("Ann!"), "{pages:?}");
    assert_eq!(pages[1], "?", "no objective, so no score");
    assert!(
        pages[2].contains("Ann") && pages[2].ends_with(",hi)"),
        "{pages:?}"
    );
    assert_eq!(pages[3], ".");
    assert!(pages[4].ends_with("Ann!?"), "{pages:?}");
    ann.until(|a| content(a).contains("resolved: true")).await;

    // The names stay as they were first filled in.
    let mut bob = Player::new(joined(&instance, "Bob").await);
    bob.wait(300).await;
    assert_eq!(read(&mut ann).await, pages);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_reader_who_may_not_use_selectors_sees_the_page_as_it_was_written() {
    let (instance, mut ann, _lists) = setup("book-player", false).await;
    give(&instance, &mut ann, r#"{selector:"@s",extra:["!"]}"#).await;
    assert_eq!(read(&mut ann).await, ["!"]);
    // Vanilla marks the book as resolved all the same.
    ann.until(|a| content(a).contains("resolved: true")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_book_whose_names_make_a_page_too_long_stays_as_written() {
    let (instance, mut ann, _lists) = setup("book-long", true).await;
    let mut bob = Player::new(joined(&instance, "Bob").await);
    bob.wait(100).await;
    // Some 150 bytes of JSON for each name.
    let part = format!(
        r#"{{text:"",extra:[{}]}}"#,
        [r#"{selector:"@a"}"#; 300].join(",")
    );
    give(&instance, &mut ann, &format!(r#"{part},{{text:"end"}}"#)).await;
    assert_eq!(read(&mut ann).await, ["", "end"]);
    assert!(
        content(&ann).contains("resolved: true"),
        "{}",
        content(&ann)
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lectern_fills_in_the_book_for_whoever_puts_it_there() {
    let (instance, mut ann, _lists) = setup("book-lectern", false).await;
    let mut bob = Player::new(joined(&instance, "Bob").await);
    give(&instance, &mut ann, r#"{selector:"@s"}"#).await;
    scene::block(&instance, LECTERN, "lectern");
    ann.until(|a| a.client.block_at(1, 63, 1) != state_of("air"))
        .await;
    ann.use_on(LECTERN).await;
    ann.until(|a| a.own.at(36).is_none()).await;
    bob.use_on(LECTERN).await;
    bob.until(|b| b.open.is_some()).await;
    let shown = format!("{:?}", bob.screen().components);
    assert!(shown.contains("Ann"), "{shown}");
    instance.shutdown().await;
}

const NBT_PAGES: &str = r#"
    {nbt:"Health",entity:"@s"},
    {nbt:"SelectedItem.id",entity:"@s",plain:true},
    {nbt:"Health",entity:"@e[type=cow]",plain:true,extra:["!"]},
    {nbt:"Items[].count",block:"2 63 2",plain:true,separator:"+"},
    {nbt:"CustomName",block:"2 63 2",interpret:true},
    {nbt:"missing",storage:"a:b",extra:["?"]},
    {nbt:"{}",block:"2 90 2",extra:["?"]}
"#;

#[tokio::test]
async fn the_first_read_fills_in_nbt_parts() {
    let (instance, mut ann, _lists) = setup("book-nbt", true).await;
    give(&instance, &mut ann, NBT_PAGES).await;
    scene::summon(&instance, "cow", [3.5, 63.0, 3.5], "{NoAI:1b}");
    let items =
        r#"[{Slot:0b,id:"minecraft:stone",count:2},{Slot:1b,id:"minecraft:stone",count:3}]"#;
    let chest = format!(r#"chest{{CustomName:{{text:"Loot",color:"red"}},Items:{items}}}"#);
    scene::block(&instance, [2, 63, 2], &chest);
    ann.until(|a| a.client.block_at(2, 63, 2) != state_of("air"))
        .await;

    let pages = read(&mut ann).await;
    assert_eq!(
        pages,
        [
            "[gold]20.0[red]f",
            "\"minecraft:written_book\"",
            "10.0f!",
            "2+3",
            "[red]Loot",
            "?",
            "?",
        ]
    );
    ann.until(|a| content(a).contains("resolved: true")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lectern_that_gets_its_book_from_block_data_fills_it_in() {
    let (instance, mut ann, _lists) = setup("book-lectern-data", false).await;
    let content = r#"{title:"a",author:"b",pages:[{selector:"@a",extra:[{selector:"@s"},"!"]}]}"#;
    let components = format!(r#"{{"minecraft:written_book_content":{content}}}"#);
    let book = format!(r#"{{id:"minecraft:written_book",count:1,components:{components}}}"#);
    let filled = format!("lectern[has_book=true]{{Book:{book}}}");
    scene::block(&instance, LECTERN, &filled);
    ann.until(|a| a.client.block_at(1, 63, 1) != state_of("air"))
        .await;
    ann.use_on(LECTERN).await;
    ann.until(|a| a.open.is_some()).await;
    let shown = format!("{:?}", ann.screen().components);
    // The lectern reads the book, so there is no `@s`.
    assert!(
        shown.contains("Ann") && !shown.contains("selector"),
        "{shown}"
    );
    assert!(shown.contains("resolved: true"), "{shown}");
    instance.shutdown().await;
}
