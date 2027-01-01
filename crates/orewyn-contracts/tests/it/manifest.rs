//! Manifests: what is read, and what is refused with which reason.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_contracts::{
    Manifest, ManifestError, field_conflicts, manifests_from_section, manifests_from_wasm,
};
use orewyn_model::model::permission::NO_LEVEL;

#[test]
fn a_full_manifest_is_read() {
    let m = Manifest::parse(
        r#"
id = "test:status"
version = "1.4"
roles = ["game", "proxy"]
[requires]
"t:b/api" = "^2.1"
[optional]
"t:a/api" = "^1"
[provides]
"t:c/api" = "1.4"
[permissions]
network = false
request = ["host:players/read"]
[queries.players]
read = ["host:player/profile"]
[events."orewyn:status/ping"]
sets = ["motd", "sample"]
[components."test:count"]
size = 4
"#,
    )
    .unwrap();
    assert_eq!(m.id.as_str(), "test:status");
    assert_eq!(m.version.to_string(), "1.4.0");
    assert_eq!(m.provides["t:c/api"].to_string(), "1.4.0");
    assert_eq!(m.queries["players"].read, ["host:player/profile"]);
}

#[test]
fn a_named_permission_takes_a_level_a_description_or_neither() {
    let m = Manifest::parse(
        r#"
id = "test:a"
version = "1"
[named-permissions]
"test:level" = 2
"test:marker" = {}
"test:off" = false
"test:told" = { description = "Told", level = 1 }
"#,
    )
    .unwrap();
    let read: Vec<(&str, u8, &str)> = m
        .named_permissions
        .iter()
        .map(|(name, p)| (name.as_str(), p.level, p.description.as_str()))
        .collect();
    assert_eq!(
        read,
        [
            ("test:level", 2, ""),
            ("test:marker", NO_LEVEL, ""),
            ("test:off", NO_LEVEL, ""),
            ("test:told", 1, "Told"),
        ]
    );
    for bad in ["5", "true", "-1", "\"2\"", "{ level = 5 }", "{ levle = 1 }"] {
        let text =
            format!("id = \"test:a\"\nversion = \"1\"\n[named-permissions]\n\"test:x\" = {bad}");
        Manifest::parse(&text).expect_err(bad);
    }
}

#[test]
fn bad_ids_are_refused() {
    for id in [
        "nocolon",
        "Upper:case",
        "a:",
        "a:b//c",
        "a:b/",
        "1a:b",
        "a b:c",
    ] {
        let text = format!("id = {id:?}\nversion = \"1\"");
        assert!(
            matches!(Manifest::parse(&text), Err(ManifestError::BadId(_))),
            "{id}"
        );
    }
}

fn refused(body: &str) -> String {
    let text = format!("id = \"a:b\"\nversion = \"1\"\n{body}");
    Manifest::parse(&text).unwrap_err().to_string()
}

#[test]
fn a_scaling_table_is_refused_and_says_to_delete_it() {
    let why = refused("[scaling]\nsafe = [\"world\"]");
    assert!(
        why.contains("the plugin now runs once, so delete the `[scaling]` table"),
        "{why}"
    );
}

#[test]
fn cookies_need_the_login_event_and_a_namespace() {
    assert!(refused("cookies = [\"acme:ticket\"]").contains("orewyn:player/login"));
    assert!(refused("cookies = [\"ticket\"]").contains("not a `namespace:path`"));
}

#[test]
fn sockets_and_unknown_keys_are_refused() {
    assert!(refused("[permissions]\nnetwork = true").contains("no sockets"));
    assert!(refused("surprise = 1").contains("surprise"));
}

#[test]
fn queries_need_the_permissions_they_use() {
    let q = "[queries.q]\nread = [\"host:player/profile\"]";
    assert!(refused(q).contains("host:players/read"));
    let w = "[queries.q]\nwith = [\"host:player/profile\"]\nwrite = [\"other:thing\"]\n\
             [permissions]\nrequest = [\"host:players/read\"]";
    assert!(refused(w).contains("host:components/write:other:thing"));
}

#[test]
fn events_and_fields_must_exist() {
    assert!(refused("[events.\"orewyn:nope/x\"]").contains("unknown event"));
    assert!(refused("[events.\"orewyn:status/ping\"]\nsets = [\"colour\"]").contains("no field"));
}

#[test]
fn a_required_answer_is_for_a_decision_on_an_event_that_can_be_cancelled() {
    let with = |event: &str, rest: &str| format!("[events.\"{event}\"]\n{rest}");
    let chat = "orewyn:player/chat";
    let text = with(chat, "closed = true\nsets = [\"message\"]");
    let manifest = Manifest::parse(&format!("id = \"a:b\"\nversion = \"1\"\n{text}")).unwrap();
    assert!(manifest.has_required_check());
    let why = refused(&with(chat, "closed = true\nreact = true"));
    assert!(why.contains("needs a decision"), "{why}");
    let ping = with("orewyn:status/ping", "closed = true\nsets = [\"motd\"]");
    let why = refused(&ping);
    assert!(why.contains("with `cancel`"), "{why}");
    let why = refused(&with("other:plugin/event", "closed = true"));
    assert!(why.contains("another plugin"), "{why}");
}

#[test]
fn a_component_belongs_to_its_plugins_namespace() {
    assert!(refused("[components.\"other:x\"]\nsize = 4").contains("namespace"));
}

#[test]
fn one_section_holds_many_manifests_and_the_same_id_twice_is_refused() {
    let two = "id = \"a:one\"\nversion = \"1\"\n---\n\
               id = \"a:one/child\"\nversion = \"1\"\n";
    let all = manifests_from_section(two.as_bytes()).unwrap();
    assert_eq!(all.len(), 2);
    let dup = "id = \"a:one\"\nversion = \"1\"\n---\n\
               id = \"a:one\"\nversion = \"1\"\n";
    assert!(matches!(
        manifests_from_section(dup.as_bytes()),
        Err(ManifestError::Duplicate(_))
    ));
}

/// The text of `count` manifests, each with permissions of about `bytes` bytes.
fn section_of(count: usize, bytes: usize) -> String {
    let request = "\"host:blocks/read\", ".repeat(bytes / 20);
    let docs: Vec<String> = (0..count)
        .map(|n| {
            format!("id = \"a:p{n}\"\nversion = \"1\"\n[permissions]\nrequest = [{request}]\n")
        })
        .collect();
    docs.join("---\n")
}

#[test]
fn a_package_holds_at_most_256_manifests() {
    // A manifest of a large package repeats the permissions of all its plugins.
    let text = section_of(256, 2048);
    assert_eq!(manifests_from_section(text.as_bytes()).unwrap().len(), 256);
    let why = manifests_from_section(section_of(257, 0).as_bytes()).unwrap_err();
    assert!(why.to_string().contains("the limit is 256"), "{why}");
}

#[test]
fn a_manifest_section_is_at_most_1_mib() {
    let why = manifests_from_section(&vec![b'#'; (1 << 20) + 1]).unwrap_err();
    assert!(why.to_string().contains("the limit is 1048576"), "{why}");
}

/// A WebAssembly module with one custom section.
fn wasm_with(name: &str, data: &[u8]) -> Vec<u8> {
    let mut body = vec![u8::try_from(name.len()).unwrap()];
    body.extend_from_slice(name.as_bytes());
    body.extend_from_slice(data);
    let mut wasm = b"\0asm\x01\0\0\0".to_vec();
    wasm.push(0);
    // Sections of the test are short, so one byte holds the size.
    wasm.push(u8::try_from(body.len()).unwrap().min(127));
    wasm.extend_from_slice(&body);
    wasm
}

#[test]
fn the_custom_section_is_found_in_a_wasm_file() {
    let data = b"id = \"a:b\"\nversion = \"1\"\n";
    let wasm = wasm_with("orewyn:manifest", data);
    // The helper writes a one byte size, so keep the section short.
    assert!(data.len() + 14 < 128);
    assert_eq!(manifests_from_wasm(&wasm).unwrap()[0].id.as_str(), "a:b");
    let other = wasm_with("name", data);
    assert_eq!(
        manifests_from_wasm(&other).unwrap_err(),
        ManifestError::NoSection
    );
    assert!(matches!(
        manifests_from_wasm(b"not wasm"),
        Err(ManifestError::Wasm(_))
    ));
}

#[test]
fn a_proxy_plugin_cannot_subscribe_to_an_event_that_a_proxy_never_raises() {
    let parse = |roles: &str, event: &str| {
        Manifest::parse(&format!(
            "id = \"t:roles\"\nversion = \"0.1.0\"\nroles = {roles}\n\
             [events.\"{event}\"]\n"
        ))
    };
    assert!(parse("[\"proxy\"]", "orewyn:player/login").is_ok());
    assert!(parse("[\"proxy\", \"game\"]", "orewyn:player/join").is_ok());
    for event in ["orewyn:player/join", "orewyn:status/ping"] {
        let why = parse("[\"proxy\"]", event).unwrap_err().to_string();
        assert!(why.contains("other roles"), "{why}");
    }
}

#[test]
fn a_permission_plugin_must_hear_when_permissions_are_wanted() {
    let asks = "[permissions]\nrequest = [\"host:permissions/write\"]\n";
    let error = refused(asks);
    assert!(error.contains("permissions-wanted"), "{error}");
    let hears = "[events.\"orewyn:world/permissions-wanted\"]\n";
    let toml = format!("id = \"a:b\"\nversion = \"1\"\n{asks}{hears}");
    assert!(Manifest::parse(&toml).unwrap().sets_permissions());
}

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
    for (second, why) in [(&below, "same fixed text"), (&name, "matches `acme:ban.1` of acme:b")] {
        let error = field_conflicts(&[&family, second]).unwrap_err().to_string();
        assert!(error.contains(why) && error.contains("acme:a"), "{error}");
    }
    assert!(field_conflicts(&[&family, &other]).is_ok());
}
