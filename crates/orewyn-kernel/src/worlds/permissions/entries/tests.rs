//! What decides a permission of a player, and what a list is refused for.

use super::*;

fn names(allow: &str, deny: &str) -> Result<PermissionEntries, String> {
    PermissionEntries::read([allow, deny], ["", ""], &Expressions::default())
}

fn player(plugins: &[(&str, &str)]) -> PlayerPermissions {
    let mut out = PlayerPermissions::default();
    for (at, (allow, deny)) in plugins.iter().enumerate() {
        let entries = names(allow, deny).unwrap();
        assert!(out.set(&format!("test:p{at}"), entries));
    }
    out
}

#[test]
fn the_most_specific_entry_decides() {
    let p = player(&[("*\na:command.warp", "a:command.*\na:command.kit.*")]);
    let cases = [
        ("a:command.warp", Some(true)),
        ("a:command.warp.set", Some(false)),
        ("a:command.kit.give", Some(false)),
        ("a:command", Some(true)),
        ("b:fly", Some(true)),
    ];
    for (name, wanted) in cases {
        assert_eq!(p.value(name), wanted, "{name}");
    }
    assert_eq!(player(&[("a:*", "")]).value("b:fly"), None);
}

#[test]
fn a_denial_wins_over_an_allowance_that_is_as_specific() {
    let p = player(&[("a:fly\nb:*", ""), ("", "a:fly\nb:*"), ("a:fly\nb:x", "")]);
    assert_eq!(p.value("a:fly"), Some(false));
    assert_eq!(p.value("b:y"), Some(false));
    assert_eq!(p.value("b:x"), Some(true));
}

#[test]
fn a_wrong_list_is_refused() {
    let long = "a".repeat(MAX_NAME + 1);
    let many: Vec<String> = (0..=MOST_ENTRIES).map(|n| format!("a:{n}")).collect();
    let wrong = ["a:b*", "a:*.b", "**", "a b", "a\u{202e}", "a\n\nb", &long];
    for allow in wrong.into_iter().chain([many.join("\n").as_str()]) {
        assert!(names(allow, "").is_err(), "{allow:?}");
    }
    assert!(names("a:b", "a:b").is_err());
    assert!(names("", "").is_ok());
}

#[test]
fn a_player_who_waits_has_nothing_until_every_plugin_has_answered() {
    let mut p = player(&[("a:b", "")]);
    p.wait_for(["test:w".to_owned()].into());
    assert_eq!(p.value("a:b"), Some(false));
    assert!(p.set("test:w", PermissionEntries::default()));
    assert_eq!(p.value("a:b"), Some(true));
    assert!(p.keep(&BTreeSet::new()) && p.is_empty());
}

#[test]
fn setting_the_same_again_changes_nothing() {
    let mut p = player(&[("a:b", "")]);
    let again = names("a:b", "").unwrap();
    assert!(!p.set("test:p0", again));
    assert!(p.set("test:p0", PermissionEntries::default()));
    assert!(p.is_empty() && !p.set("test:p0", PermissionEntries::default()));
}

/// A player of whom each plugin says names and expressions.
fn with(plugins: &[([&str; 2], [&str; 2])]) -> PlayerPermissions {
    let compiled = Expressions::default();
    let mut out = PlayerPermissions::default();
    for (at, (names, expressions)) in plugins.iter().enumerate() {
        let entries = PermissionEntries::read(*names, *expressions, &compiled).unwrap();
        out.set(&format!("test:p{at}"), entries);
    }
    out
}

#[test]
fn a_name_goes_before_an_expression_and_that_before_a_star() {
    let all = [
        (["a:kit.gold", "a:kit.*"], ["a:kit\\..*", ""]),
        (["a:*", "a:warp.home"], ["", "a:warp\\..*"]),
        (["", ""], ["a:warp\\.h.*\na:x\\d+", "a:x1"]),
    ];
    let mut turned = all;
    turned.reverse();
    let cases = [
        ("a:kit.gold", Some(true)),
        ("a:kit.iron", Some(true)),
        ("a:warp.home", Some(false)),
        ("a:warp.hub", Some(false)),
        ("a:x1", Some(false)),
        ("a:x2", Some(true)),
        ("a:x2y", Some(true)),
        ("b:fly", None),
    ];
    for p in [with(&all), with(&turned)] {
        for (name, wanted) in cases {
            assert_eq!(p.value(name), wanted, "{name}");
        }
    }
}

#[test]
fn an_expression_matches_a_whole_name() {
    let p = with(&[(["", ""], ["a:fly|a:swim", ""])]);
    assert_eq!(p.value("a:swim"), Some(true));
    for name in ["a:flyer", "ba:swim", "a:"] {
        assert_eq!(p.value(name), None, "{name}");
    }
}

#[test]
fn a_wrong_expression_or_too_many_are_refused() {
    let compiled = Expressions::default();
    let read =
        |allow: &str, deny: &str| PermissionEntries::read(["", ""], [allow, deny], &compiled);
    let many: Vec<String> = (0..=MOST_EXPRESSIONS).map(|n| format!("a:{n}")).collect();
    let most = many[1..].join("\n");
    assert!(read(&most, &most[..0]).is_ok());
    assert!(read(&most, &most[..3]).is_err(), "both lists");
    let long = "a".repeat(257);
    let big = "a:\\w{200}{200}";
    let wrong = ["a:(", "a)|(b", "a b", "(?x)a#", "a:x\n\ny", &long, big];
    for allow in wrong.into_iter().chain([many.join("\n").as_str()]) {
        assert!(read(allow, "").is_err(), "{allow:?}");
    }
    assert!(read("a:x", "a:x").is_err());
}

#[test]
fn an_expression_is_compiled_once() {
    let compiled = Expressions::default();
    let read = || PermissionEntries::read(["", ""], ["a:.*", ""], &compiled).unwrap();
    let (a, b) = (read(), read());
    assert!(Arc::ptr_eq(
        &a.expressions["a:.*"].1,
        &b.expressions["a:.*"].1
    ));
    assert_eq!(a, b);
}
