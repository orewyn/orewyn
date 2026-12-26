//! A plugin's book and sign editor, against the test plugin `test:screens`.

use std::path::PathBuf;

use orewyn::tools::harness::prelude::*;

#[test]
fn a_plugin_opens_a_book_and_reads_what_is_typed_on_a_sign_that_is_not_there() {
    let package = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_screens.wasm");
    let command = |what: &str| Action::Command(format!("screens {what}"));
    let typed =
        |first: &str| Action::TypeSign([first, "§cred", "three", "four"].map(str::to_owned));
    Scenario::new()
        .arena()
        .package_under_test(package)
        .player("alice")
        .steps(18)
        .at(2, "alice", command("book"))
        .at(5, "alice", Action::ClickMessage)
        .at(7, "alice", command("sign"))
        .at(8, "alice", command("sign"))
        // The editor's sign is four blocks below the player, in the floor.
        .observe_block(10, "alice", 1, 60, 0)
        .at(11, "alice", typed("one"))
        .observe_block(14, "alice", 1, 60, 0)
        // The editor is closed, so nothing opened this answer.
        .at(15, "alice", typed("again"))
        .assert(|view| {
            eprintln!("LOG {:?}", view.log());
            let books: Vec<_> = view.log().of_kind("book");
            assert_eq!(books.len(), 1, "{books:?}");
            assert!(books[0].value.contains("[Next]"), "{:?}", books[0]);
            assert!(books[0].value.ends_with("The end"), "{:?}", books[0]);
            // The second editor takes the first one's place, on another position.
            let editors = view.log().of_kind("sign-editor");
            assert_eq!(editors.len(), 2, "{editors:?}");
            assert_ne!(editors[0].value, editors[1].value);
            assert_eq!(
                view.messages("alice"),
                ["clicked 7 page two", "sign 3: one|red|three|four"]
            );
            let blocks = view.blocks("alice");
            assert!(blocks[0].contains("minecraft:oak_sign"), "{blocks:?}");
            assert_eq!(blocks[1], "1,60,0 minecraft:stone");
        });
}
