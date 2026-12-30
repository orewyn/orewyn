use crate::model::command::RESERVED;

use super::builtin::ALL;

/// The list of milestone 0.2.4.
const LISTED: [&str; 31] = [
    "execute",
    "forceload",
    "help",
    "list",
    "msg",
    "say",
    "me",
    "teleport",
    "gamemode",
    "gamerule",
    "difficulty",
    "give",
    "clear",
    "setblock",
    "fill",
    "time",
    "seed",
    "setworldspawn",
    "kick",
    "ban",
    "ban-ip",
    "pardon",
    "whitelist",
    "op",
    "deop",
    "stop",
    "transfer",
    "locate",
    "banlist",
    "dialog",
    "place",
];

#[test]
fn the_table_parses_and_the_commands_that_operate_are_built_in() {
    for b in ALL {
        assert_eq!(b.spec().syntaxes.len(), b.syntax_count(), "{}", b.name);
    }
    // The proxy provides `instance`, and no instance behind it may take the name.
    for name in RESERVED.into_iter().filter(|name| *name != "instance") {
        assert!(ALL.iter().any(|b| b.name == name), "{name}");
    }
}

#[test]
fn every_listed_command_is_built_in() {
    for name in LISTED {
        assert!(ALL.iter().any(|b| b.spec().is_called(name)), "{name}");
    }
}

#[test]
fn version_is_free_for_a_plugin_and_stays_when_game_commands_are_off() {
    assert!(!RESERVED.contains(&"version"));
    assert!(super::env::game_commands().all(|name| name != "version"));
}
