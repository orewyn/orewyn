//! Manifests: what is read, and what is refused with which reason.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod common;

use loam_plugin::{Manifest, ManifestError, manifests_from_section, manifests_from_wasm};

#[test]
fn a_full_manifest_is_read() {
    let m = Manifest::parse(
        r#"
id = "example:status"
version = "1.4"
kind = "extension"
roles = ["game", "proxy"]
[requires]
"t:b/api" = "^2.1"
[optional]
"t:a/api" = "^1"
[provides]
"t:c/api" = "1.4"
[scaling]
safe = ["instance"]
[permissions]
network = false
request = ["host:players/read"]
[queries.players]
read = ["host:player/profile"]
[events."loam:status/ping"]
sets = ["motd", "sample"]
[components."example:count"]
size = 4
"#,
    )
    .unwrap();
    assert_eq!(m.id.as_str(), "example:status");
    assert_eq!(m.version.to_string(), "1.4.0");
    assert_eq!(m.provides["t:c/api"].to_string(), "1.4.0");
    assert_eq!(m.queries["players"].read, ["host:player/profile"]);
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
        let text = format!("id = {id:?}\nversion = \"1\"\nkind = \"extension\"");
        assert!(
            matches!(Manifest::parse(&text), Err(ManifestError::BadId(_))),
            "{id}"
        );
    }
}

fn refused(body: &str) -> String {
    let text = format!("id = \"a:b\"\nversion = \"1\"\nkind = \"extension\"\n{body}");
    Manifest::parse(&text).unwrap_err().to_string()
}

#[test]
fn another_scope_is_refused_and_names_the_milestone() {
    assert!(refused("[scaling]\nsafe = [\"world\"]").contains("0.0.3"));
    assert!(refused("[scaling]\nsafe = [\"region\"]").contains("0.0.6"));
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
    assert!(refused("[events.\"loam:nope/x\"]").contains("unknown event"));
    assert!(refused("[events.\"loam:status/ping\"]\nsets = [\"colour\"]").contains("no field"));
}

#[test]
fn a_component_belongs_to_its_plugins_namespace() {
    assert!(refused("[components.\"other:x\"]\nsize = 4").contains("namespace"));
}

#[test]
fn one_section_holds_many_manifests_and_the_same_id_twice_is_refused() {
    let two = "id = \"a:one\"\nversion = \"1\"\nkind = \"extension\"\n---\n\
               id = \"a:one/child\"\nversion = \"1\"\nkind = \"extension\"\n";
    let all = manifests_from_section(two.as_bytes()).unwrap();
    assert_eq!(all.len(), 2);
    let dup = "id = \"a:one\"\nversion = \"1\"\nkind = \"extension\"\n---\n\
               id = \"a:one\"\nversion = \"1\"\nkind = \"extension\"\n";
    assert!(matches!(
        manifests_from_section(dup.as_bytes()),
        Err(ManifestError::Duplicate(_))
    ));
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
    let data = b"id = \"a:b\"\nversion = \"1\"\nkind = \"extension\"\n";
    let wasm = wasm_with("loam:manifest", data);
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
