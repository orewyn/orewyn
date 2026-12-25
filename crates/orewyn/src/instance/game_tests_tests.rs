#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use super::file;

#[test]
fn an_id_cannot_leave_its_folder() {
    let root = Path::new("data");
    assert_eq!(
        file(root, "acme:a/b", "structure", "nbt"),
        Some(root.join("acme/structure/a/b.nbt"))
    );
    for id in [
        "..:a", "a:../b", "a:b/../c", "a:/etc", "a:", "A:b", "a:b\\c",
    ] {
        assert_eq!(file(root, id, "structure", "nbt"), None, "{id}");
    }
}
