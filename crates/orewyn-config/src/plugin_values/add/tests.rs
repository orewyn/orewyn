use super::add_key;

fn add(path: &str, text: &str, key: &str) -> Result<Option<String>, String> {
    add_key(path, text, key, "8", "Players.\nIn an arena.")
}

fn added(path: &str, text: &str, key: &str) -> String {
    match add(path, text, key) {
        Ok(Some(new)) => new,
        other => panic!("{text:?}: {other:?}"),
    }
}

#[test]
fn a_toml_key_is_added_once_and_the_comments_stay() {
    let text = "# mine\nspeed = 2 # fast\n";
    assert_eq!(
        added("a.toml", text, "arena.size"),
        "# mine\nspeed = 2 # fast\n\n[arena]\n# Players.\n# In an arena.\nsize = 8\n"
    );
    assert_eq!(add("a.toml", text, "speed"), Ok(None));
    assert!(add("a.toml", text, "speed.x").is_err());
    assert!(add("a.toml", text, &"a.".repeat(100)).is_err());
    assert!(add_key("a.toml", text, "a", "not toml", "").is_err());
}

#[test]
fn a_yaml_key_goes_to_the_end_of_its_table_under_its_comment() {
    let text = "# mine\narena:\n    names: [pit, sky]  # two\n\n# The speed.\nspeed: 2\n";
    assert_eq!(
        added("a.yml", text, "arena.size"),
        "# mine\narena:\n    names: [pit, sky]  # two\n    # Players.\n    # In an arena.\n\
         \x20   size: 8\n\n# The speed.\nspeed: 2\n"
    );
    let comment = "    # Players.\n    # In an arena.\n";
    for (text, key, want) in [
        ("", "a", "# Players.\n# In an arena.\na: 8\n".to_owned()),
        (
            "# only\n",
            "a.on",
            "# only\na:\n  # Players.\n  # In an arena.\n  \"on\": 8\n".to_owned(),
        ),
        (
            "a:\n    b: |\n      # text\n",
            "a.c",
            format!("a:\n    b: |\n      # text\n{comment}    c: 8\n"),
        ),
        (
            "a:\n    b:\n    - x\nz: 1",
            "a.c",
            format!("a:\n    b:\n    - x\n{comment}    c: 8\nz: 1"),
        ),
        (
            "a: 1\r\n",
            "b",
            "a: 1\r\n# Players.\r\n# In an arena.\r\nb: 8\r\n".to_owned(),
        ),
        (
            "a: 1",
            "b",
            "a: 1\n# Players.\n# In an arena.\nb: 8\n".to_owned(),
        ),
        (
            "a: .nan\n...\n",
            "b",
            "a: .nan\n# Players.\n# In an arena.\nb: 8\n...\n".to_owned(),
        ),
    ] {
        assert_eq!(added("a.yaml", text, key), want, "{text:?}");
    }
    assert_eq!(add("a.yml", text, "arena.names"), Ok(None));
}

#[test]
fn a_json_key_goes_to_the_end_of_its_object() {
    for (text, key, want) in [
        ("", "a", "{\n  \"a\": 8\n}\n"),
        ("{}", "a.b", "{\n  \"a\": {\n    \"b\": 8\n  }\n}"),
        (
            "{\"a\": {\"x\": 1}, \"n\": null}",
            "a.b",
            "{\"a\": {\"x\": 1, \"b\": 8}, \"n\": null}",
        ),
        (
            "\u{feff}{\n\t\"z\": 1,\n\t\"a\": {\n\t\t\"x\": [1,\n 2]\n\t}\n}\n",
            "a.b",
            "\u{feff}{\n\t\"z\": 1,\n\t\"a\": {\n\t\t\"x\": [1,\n 2],\n\t\t\"b\": 8\n\t}\n}\n",
        ),
        (
            "{\r\n  \"x\": 1\r\n}",
            "b",
            "{\r\n  \"x\": 1,\r\n  \"b\": 8\r\n}",
        ),
    ] {
        assert_eq!(added("a.json", text, key), want, "{text:?}");
    }
    assert_eq!(add("a.json", "{\"a\": 1}", "a"), Ok(None));
}

#[test]
fn what_cannot_be_added_without_a_change_is_refused() {
    for (path, text, key) in [
        ("a.yml", "a: {}\n", "a.b"),
        ("a.yml", "{x: 1}\n", "b"),
        ("a.yml", "a:\n", "a.b"),
        ("a.yml", "a:\n", "a"),
        ("a.yml", "a: 1\n", "a.b"),
        ("a.yml", "a: |+\n  x\n\n", "b"),
        ("a.yml", "a: [", "b"),
        ("a.json", "{\"a\": null}", "a"),
        ("a.json", "{\"a\": [1]}", "a.b"),
        ("a.json", "[1]", "b"),
    ] {
        let got = add(path, text, key);
        // `|+` keeps the blank line, which the new lines would follow.
        assert!(got.is_err(), "{text:?} {key}: {got:?}");
    }
    assert!(add_key("a.json", "{}", "a", "inf", "").is_err());
}

#[test]
fn each_kind_of_value_reads_back() {
    let value = "{ a = \"q\\\"\\n\", b = [1.5e20, true, 2026-12-29], c = 5.0 }";
    for path in ["a.json", "a.yml"] {
        let new = add_key(path, "", "k", value, "");
        assert!(matches!(new, Ok(Some(_))), "{path}: {new:?}");
    }
}
