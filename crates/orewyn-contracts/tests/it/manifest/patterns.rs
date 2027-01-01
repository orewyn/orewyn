//! Permissions that a regular expression registers.

use orewyn_contracts::{Manifest, field_conflicts};

/// A manifest of `id` with the tables.
fn with(id: &str, tables: &str) -> Result<Manifest, String> {
    let text = format!("id = \"{id}\"\nversion = \"1\"\n{tables}");
    Manifest::parse(&text).map_err(|e| e.to_string())
}

fn patterns(expression: &str) -> String {
    format!("[named-permission-patterns]\n'{expression}' = 2\n")
}

#[test]
fn an_expression_matches_whole_names_and_is_never_expanded() {
    let m = with("acme:a", &patterns(r"acme:deathban\.\d+[smhd]")).expect("parses");
    assert!(m.declares_permission("acme:deathban.90m"));
    for name in [
        "acme:deathban.90x",
        "acme:deathban.90m2",
        "xacme:deathban.90m",
        "acme:deathban.*",
        &format!("acme:deathban.{}m", "9".repeat(256)),
    ] {
        assert!(!m.declares_permission(name), "{name}");
    }
}

#[test]
fn a_wrong_expression_is_refused() {
    let long = format!("acme:a\\.{}", "a".repeat(256));
    for (expression, why) in [
        (r"acme:a\.(", "the expression"),
        (r"other:a\.\d", "fixed text `acme:`"),
        (r"acme:a\.1|acme:b\.2|x", "fixed text `acme:`"),
        (r"(?i)acme:a\.\d", "fixed text `acme:`"),
        (r"acme:a\.(\d{999}){99}", "the expression"),
        (long.as_str(), "over 256 bytes"),
    ] {
        let error = with("acme:a", &patterns(expression)).expect_err(expression);
        assert!(error.contains(why), "{expression}: {error}");
    }
    let two = format!("{}'acme:a\\.b\\.\\d' = 0\n", patterns(r"acme:a\.\d"));
    let error = with("acme:a", &two).expect_err("overlap");
    assert!(error.contains("as one with `|`"), "{error}");
}

#[test]
fn two_plugins_cannot_share_a_name_through_an_expression() {
    let family = with("acme:a", &patterns(r"acme:ban\.\d+")).expect("parses");
    let below = with("acme:b", &patterns(r"acme:ban\.x\.\d+")).expect("parses");
    let name = with("acme:b", "[named-permissions]\n\"acme:ban.1\" = 0\n").expect("parses");
    let other = with("acme:b", "[named-permissions]\n\"acme:ban.x\" = 0\n").expect("parses");
    for (second, why) in [
        (&below, "same fixed text"),
        (&name, "matches `acme:ban.1` of acme:b"),
    ] {
        let error = field_conflicts(&[&family, second]).unwrap_err().to_string();
        assert!(error.contains(why) && error.contains("acme:a"), "{error}");
    }
    assert!(field_conflicts(&[&family, &other]).is_ok());
}
