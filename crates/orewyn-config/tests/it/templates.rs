//! The `[templates]` table.

use orewyn_config::{Config, TemplateDef};

use crate::error_of;

#[test]
fn templates_are_read_with_their_keys_and_the_default_limit() {
    let c = Config::from_toml(
        "[templates.\"example:arena\"]\nstorage = \"vanilla:anvil\"\npath = \"templates/arena\"\npreload = true\n",
    )
    .expect("config");
    assert_eq!(c.templates.max_chunks, 4096);
    assert_eq!(
        c.templates.templates,
        [TemplateDef {
            id: "example:arena".to_owned(),
            storage: "vanilla:anvil".to_owned(),
            path: "templates/arena".to_owned(),
            preload: true,
        }]
    );
    let c = Config::from_toml("[templates]\nmax-chunks = 9\n").expect("config");
    assert_eq!(
        (c.templates.max_chunks, c.templates.templates.len()),
        (9, 0)
    );
}

#[test]
fn bad_templates_are_refused_with_a_reason() {
    let t = |keys: &str| error_of(&format!("[templates.\"a:b\"]\n{keys}"));
    assert!(t("path = \"p\"\n").contains("storage"));
    assert!(t("storage = \"vanilla:anvil\"\n").contains("path"));
    assert!(t("storage = \"Not An Id\"\npath = \"p\"\n").contains("templates"));
    assert!(t("storage = \"a:s\"\npath = \"p\"\nseed = \"1\"\n").contains("seed"));
    assert!(error_of("[templates]\nmax-chunks = 0\n").contains("max-chunks"));
    assert!(
        error_of("[templates.\"Arena\"]\nstorage = \"a:s\"\npath = \"p\"\n")
            .contains("template ID")
    );
}
