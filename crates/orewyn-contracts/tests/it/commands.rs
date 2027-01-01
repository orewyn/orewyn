//! The commands that the code of a package declares.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_contracts::{
    COMMANDS_SECTION, GraphError, Manifest, NamedPermission, field_conflicts, manifests_from_wasm,
    wasm_with_manifests,
};

/// A module with an `orewyn:commands` section, then the manifest of `x:a`.
fn package(lines: &str) -> Vec<u8> {
    let mut payload = vec![u8::try_from(COMMANDS_SECTION.len()).unwrap()];
    payload.extend_from_slice(COMMANDS_SECTION.as_bytes());
    payload.extend_from_slice(lines.as_bytes());
    assert!(payload.len() < 16_384);
    let mut wasm = b"\0asm\x01\0\0\0".to_vec();
    wasm.push(0);
    // A two-byte LEB128 length.
    wasm.push(u8::try_from(payload.len() & 0x7f).unwrap() | 0x80);
    wasm.push(u8::try_from(payload.len() >> 7).unwrap());
    wasm.extend_from_slice(&payload);
    wasm_with_manifests(
        &wasm,
        "id = \"x:a\"\nversion = \"1.0.0\"\n\
         [named-permissions]\n\"x:warp\" = 2\n",
    )
}

fn line(syntax: &str, extra: &str) -> String {
    format!("{{\"plugin\":\"x:a\",\"syntax\":\"{syntax}\"{extra}}}\n")
}

fn read(lines: &str) -> Result<Manifest, String> {
    let mut all = manifests_from_wasm(&package(lines)).map_err(|e| e.to_string())?;
    all.pop().ok_or_else(|| "no manifest".to_owned())
}

#[test]
fn the_forms_of_a_command_are_ordered_by_how_specific_they_are() {
    let lines = [
        line("kit <name:word>", ""),
        line("kit   list", ""),
        line("kit give <who:players>", ",\"level\":3"),
        line("warp <to:a|b>", ",\"permission\":\"x:warp\""),
    ]
    .concat();
    let m = read(&lines).unwrap();
    let patterns: Vec<_> = m.commands["kit"]
        .syntaxes
        .iter()
        .map(|s| (s.pattern.as_str(), s.permission.as_str(), s.open))
        .collect();
    assert_eq!(
        patterns,
        [
            ("kit list", "x:command.kit.list", true),
            ("kit give <who:players>", "x:command.kit.give", false),
            ("kit <name:word>", "x:command.kit", true),
        ]
    );
    assert_eq!(m.named_permissions["x:command.kit.give"].level, 3);
    assert_eq!(m.named_permissions["x:command.kit"].level, 0);
    assert_eq!(m.commands["warp"].syntaxes[0].permission, "x:warp");
    assert!(m.events["orewyn:player/command"].react);
}

#[test]
fn forms_and_aliases_of_a_command_share_its_permission() {
    let lines = [
        line("base", ""),
        line("base <name:word>", ",\"level\":2"),
        line("b", ",\"alias_of\":\"base\""),
    ]
    .concat();
    let m = read(&lines).unwrap();
    let ways = m.commands.values().flat_map(|c| &c.syntaxes);
    assert!(ways.clone().all(|s| s.permission == "x:command.base"));
    assert_eq!(ways.filter(|s| s.open).count(), 2);
    assert_eq!(m.named_permissions["x:command.base"].level, 2);
}

#[test]
fn a_plugin_takes_the_name_of_a_command_that_operates_the_instance() {
    for name in ["kick", "stop", "help", "op"] {
        assert!(read(&line(name, "")).unwrap().commands.contains_key(name));
    }
}

#[test]
fn a_command_that_cannot_work_is_refused_with_the_reason() {
    for (lines, why) in [
        (line("Kick", ""), "cannot be the name"),
        (line("<a:word>", ""), "cannot be the name"),
        (line("a <x:thing>", ""), "the kind is unknown"),
        (line("a <x:int> <x:int>", ""), "two arguments"),
        (line("a", ",\"level\":5"), "a level is 0 to 4"),
        (line("a", ",\"permission\":\"x:none\""), "does not list"),
        (
            line("a", ",\"level\":1,\"permission\":\"x:warp\""),
            "not both",
        ),
        (
            [line("a b", ""), line("a  b", "")].concat(),
            "declared twice",
        ),
    ] {
        let error = read(&lines).unwrap_err();
        assert!(error.contains(why), "{lines}: {error}");
    }
}

#[test]
fn two_plugins_with_one_command_name_stop_the_load() {
    let first = read(&line("warp", "")).unwrap();
    let mut second = first.clone();
    second.id = "x:b".parse().unwrap();
    let err = field_conflicts(&[&first, &second]).unwrap_err();
    assert!(matches!(err, GraphError::CommandConflict { .. }), "{err}");
}

#[test]
fn a_plugin_cannot_declare_the_permission_of_another() {
    let bank = read(&line("vault", ",\"level\":3")).unwrap();
    for taken in ["x:warp", "x:command.vault"] {
        let mut other = bank.clone();
        other.id = "x:zzz".parse().unwrap();
        other.commands.clear();
        other.named_permissions = [(taken.to_owned(), NamedPermission::of_level(0))].into();
        for set in [[&bank, &other], [&other, &bank]] {
            let err = field_conflicts(&set).unwrap_err().to_string();
            assert_eq!(
                err,
                format!(
                    "x:a and x:zzz both declare the permission `{taken}`; one plugin holds a name, so disable one of them"
                )
            );
        }
    }
}
