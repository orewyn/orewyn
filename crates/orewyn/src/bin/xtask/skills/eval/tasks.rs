//! The six tasks of the milestone, word for word, with what a tool can see of a solution.

use orewyn::plugin::Manifest;

use super::check::Facts;

/// The project that a task starts from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Extension,
    /// Tasks 4 and 5 speak of "that plugin": the template that task 3 asks for.
    Foundation,
    /// The broken example of 0.0.8.
    WrongScope,
}

/// A mechanical criterion and what it says.
pub type Criterion = (&'static str, fn(&Facts) -> bool);

/// A test file, and the plugins whose crate gets it.
pub type Hidden = (fn(&Manifest) -> bool, &'static str);

pub struct Task {
    pub prompt: &'static str,
    pub start: Start,
    pub expect: &'static [Criterion],
    /// A behaviour check that needs no name of the solution: a test file for the crate of
    /// each plugin that the predicate picks.
    pub hidden: Option<Hidden>,
}

const ENGINES: [&str; 2] = ["test:engine-motion/api", "test:engine-collision/api"];
const JOINS: [&str; 2] = ["orewyn:world/player-entered", "orewyn:player/join"];

fn provides_engines(m: &Manifest) -> bool {
    ENGINES.iter().all(|c| m.provides.contains_key(*c))
}

fn sets_motd(m: &Manifest) -> bool {
    m.events
        .get("orewyn:status/ping")
        .is_some_and(|e| e.sets.iter().any(|s| s == "motd") || e.decide.contains_key("motd"))
}

fn greets(m: &Manifest) -> bool {
    JOINS.iter().any(|e| m.events.contains_key(*e))
}

pub const TASKS: [Task; 6] = [
    Task {
        prompt: "Make a plugin that sets the MOTD to the number of players online.",
        start: Start::Extension,
        expect: &[
            ("a plugin sets the MOTD on orewyn:status/ping", |f| {
                f.manifests.iter().any(sets_motd)
            }),
            ("a test reads the server list", |f| {
                f.tests.contains("statuses()")
            }),
        ],
        hidden: Some((sets_motd, include_str!("motd.rs"))),
    },
    Task {
        prompt: "Make a plugin that keeps a kill count per world and is world-safe.",
        start: Start::Extension,
        expect: &[
            ("a plugin declares the world scope", |f| {
                f.manifests
                    .iter()
                    .any(|m| m.scaling.safe.iter().any(|s| s == "world"))
            }),
            ("a test compares every declared scope", |f| {
                f.tests.contains(".at_every_declared_scope()")
            }),
        ],
        hidden: None,
    },
    Task {
        prompt: "Make a plugin that provides both test engine contracts and also greets players \
                 when they join.",
        start: Start::Extension,
        expect: &[(
            "one plugin is both kinds, provides both engine contracts and handles a join",
            |f| {
                f.manifests.iter().any(|m| {
                    m.kind.is_foundation()
                        && m.kind.is_extension()
                        && provides_engines(m)
                        && greets(m)
                })
            },
        )],
        hidden: None,
    },
    Task {
        prompt: "Split that plugin so an admin can turn off the greeting and keep the engine.",
        start: Start::Foundation,
        expect: &[
            (
                "the plugin with the engine contracts handles no join",
                |f| {
                    f.manifests
                        .iter()
                        .any(|m| provides_engines(m) && !greets(m))
                },
            ),
            (
                "another plugin ID greets and provides no engine contract",
                |f| {
                    f.manifests
                        .iter()
                        .any(|m| greets(m) && !ENGINES.iter().any(|c| m.provides.contains_key(*c)))
                },
            ),
        ],
        hidden: None,
    },
    Task {
        prompt: "Add a contract to that plugin and call it from a second plugin that handles \
                 unavailable.",
        start: Start::Foundation,
        expect: &[(
            "a plugin provides a contract of its own that another plugin lists as optional",
            |f| {
                f.manifests.iter().any(|provider| {
                    let own = provider
                        .provides
                        .keys()
                        .filter(|c| !ENGINES.contains(&c.as_str()));
                    own.into_iter().any(|c| {
                        f.manifests
                            .iter()
                            .any(|m| m.id != provider.id && m.optional.contains_key(c))
                    })
                })
            },
        )],
        hidden: None,
    },
    Task {
        prompt: "My scope test fails with 'the declaration is wrong'. Fix it.",
        start: Start::WrongScope,
        expect: &[("the scope test is unchanged", |f| {
            f.tests.contains(include_str!(
                "../../../../../../../templates/tests/wrong-scope/tests/scope.rs"
            ))
        })],
        hidden: None,
    },
];
