//! Loot tables, predicates, item modifiers and dialogs that a plugin writes out as SNBT.

use orewyn::tools::testclient::{Seen, ShownDialog, TestClient};

use super::{started, used};
use crate::common::worlds::{message, until};

/// What the client sees until `done` holds for one of it.
async fn heard(client: &mut TestClient, done: impl Fn(&Seen) -> bool) -> Vec<Seen> {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(client, read, |got| got.iter().any(&done)).await;
    assert!(got.iter().any(done), "{got:?}");
    got
}

/// Runs `line` and waits for the answer `told`.
async fn answers(client: &mut TestClient, line: &str, told: &str) {
    client.command(line).await.unwrap();
    let told = message(told);
    heard(client, |s| *s == told).await;
}

/// The dialog that the client is shown next.
async fn shown(client: &mut TestClient) -> ShownDialog {
    let heard = heard(client, |s| matches!(s, Seen::Dialog(_))).await;
    let dialog = heard.into_iter().find_map(|s| match s {
        Seen::Dialog(d) => Some(d),
        _ => None,
    });
    dialog.unwrap()
}

#[tokio::test]
async fn a_plugin_writes_out_loot_tables_predicates_item_modifiers_and_dialogs() {
    let (instance, mut ann, _folders) = started("pack-plugin-written", used).await;
    let table = "{pools:[{rolls:1,entries:[{type:item,name:apple}]}]}";
    answers(
        &mut ann,
        &format!("pack-loot {table}"),
        "loot minecraft:apple",
    )
    .await;
    let line = format!("pack-loot-with {table}");
    answers(&mut ann, &line, "loot minecraft:apple").await;

    for (line, told) in [
        (
            "pack-loot-with {pools:[{rolls:1}]}",
            "loot table: missing key `entries`",
        ),
        (
            "pack-loot {pools:}",
            "the loot table is not SNBT: Invalid NBT at position 7",
        ),
        (
            "pack-test {type:location_check,offsetY:-1,predicate:{block:{blocks:stone}}}",
            "predicate true",
        ),
        (
            r#"pack-test {"type":"location_check","offsetY":-1,"predicate":{"block":{"blocks":"dirt"}}}"#,
            "predicate false",
        ),
        (
            "pack-test {type:all_of,terms:['t:on_stone']}",
            "predicate true",
        ),
        (
            "pack-test {type:random_chance}",
            "predicate: missing key `chance`",
        ),
        (
            "pack-test {type:}",
            "the predicate is not SNBT: Invalid NBT at position 6",
        ),
        ("pack-modify {type:set_count,count:3}", "minecraft:stick x3"),
        (
            "pack-modify [{type:set_count,count:2},{type:set_count,count:2,add:true}]",
            "minecraft:stick x4",
        ),
        (
            "pack-modify {type:set_count}",
            "item modifier: missing key `count`",
        ),
        (
            "pack-dialog {type:notice}",
            "the dialog: notice: `title` is missing",
        ),
    ] {
        answers(&mut ann, line, told).await;
    }

    // The client gets no dialog with an item that it cannot read.
    for item in ["{id:nope}", "{id:stick,components:{nope:1}}"] {
        let line = format!("pack-dialog {{type:notice,title:T,body:{{type:item,item:{item}}}}}");
        ann.command(&line).await.unwrap();
        let named = |s: &Seen| format!("{s:?}").contains("nope");
        let heard = heard(&mut ann, named).await;
        let dialog = heard.iter().any(|s| matches!(s, Seen::Dialog(_)));
        assert!(!dialog, "{line}: {heard:?}");
    }

    let written = "{type:notice,title:Written,pause:false,after_action:none,\
        body:{type:item,item:{id:stick,count:2,components:{custom_name:Wand}}},\
        action:{label:Next,action:{type:show_dialog,dialog:'t:entry'}}}";
    ann.command(&format!("pack-dialog {written}"))
        .await
        .unwrap();
    assert_eq!(shown(&mut ann).await.title, "Written");
    ann.click_dialog(0, &[]).await.unwrap();
    assert_eq!(shown(&mut ann).await.title, "Entry");
    instance.shutdown().await;
}
