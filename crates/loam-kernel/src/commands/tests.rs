use loam_model::command::RESERVED;

use super::builtin::ALL;

/// The vanilla commands that milestone 0.2.4 lists and Loam does not have
/// yet, with the milestone that brings what each acts on.
const LATER: [(&str, &str); 6] = [
    ("time", "0.2.4, with the day cycle"),
    ("give", "0.2.2"),
    ("clear", "0.2.2"),
    ("setblock", "0.2.1"),
    ("fill", "0.2.1"),
    ("locate", "0.1.5"),
];

/// The list of milestone 0.2.4. `time` comes with the day cycle.
const LISTED: [&str; 24] = [
    "help",
    "list",
    "msg",
    "say",
    "me",
    "teleport",
    "gamemode",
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
    "locate",
    "banlist",
];

#[test]
fn the_table_parses_and_its_names_are_reserved_for_plugins() {
    for b in ALL {
        assert_eq!(b.spec().syntaxes.len(), b.syntax_count(), "{}", b.name);
        assert!(RESERVED.contains(&b.name), "{}", b.name);
    }
}

#[test]
fn every_listed_command_is_built_in_or_names_its_milestone() {
    for name in LISTED {
        let built_in = ALL.iter().any(|b| b.spec().is_called(name));
        let later = LATER.iter().any(|(n, _)| *n == name);
        assert!(built_in != later, "{name}");
    }
}
