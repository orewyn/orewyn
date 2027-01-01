use std::fs;

use orewyn_shared::world::loot::LootBook;

use super::Book;

/// A tick asks for loot, so it must not go to the files again (ADR-0430).
#[test]
fn a_failed_read_is_not_tried_again() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let book = Book::new(dir.path().to_owned());
    let first = book.load().expect_err("there is no data");
    // A second read would now get further and fail on another file.
    fs::create_dir_all(dir.path().join("reports/items")).expect("a folder");
    assert_eq!(book.roll("minecraft:blocks/stone", 1).map(drop), Err(first));
}
