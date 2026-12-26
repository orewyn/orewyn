//! A restore of a backup with any manifest.

use proptest::prelude::*;

use super::{MANIFEST, restore};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn any_manifest_is_restored_or_refused(
        text in any::<String>(),
        key in "copy|name|worlds|database",
        value in r#"-?[0-9]{1,19}|"[a-z./]{0,20}"|\[\]|\{\}|\["a"\]|\[\{\}\]|true"#,
        copies in proptest::collection::vec((any::<bool>(), "a|d|x"), 0..4),
    ) {
        let entries: String = copies
            .iter()
            .map(|(database, id)| {
                ["[[copy]]\nname = \"n\"\nworlds = [\"", id, "\"]\ndatabase = ", &database.to_string(), "\n"].concat()
            })
            .collect();
        for manifest in [text, format!("{key} = {value}"), format!("[[copy]]\n{key} = {value}"), entries] {
            let Ok(dir) = tempfile::tempdir() else {
                return Err(TestCaseError::fail("no temporary folder"));
            };
            let backup = dir.path().join("backups/b");
            prop_assert!(std::fs::create_dir_all(backup.join("0")).is_ok());
            prop_assert!(std::fs::write(backup.join("1"), "data").is_ok());
            prop_assert!(std::fs::write(backup.join(MANIFEST), manifest).is_ok());
            let done = restore(&dir.path().join("backups"), "b", |id| {
                matches!(id, "a" | "d").then(|| dir.path().join(id))
            });
            // Whatever it says, only the paths of the target are written.
            for restored in done.iter().flatten() {
                prop_assert!(restored.path.ends_with("a") || restored.path.ends_with("d"));
            }
        }
    }
}
