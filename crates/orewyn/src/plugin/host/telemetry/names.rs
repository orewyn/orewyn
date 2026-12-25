//! The names that a plugin may use: its own, in its own namespace, and those of the registry.

use orewyn_shared::world::telemetry::{Attribute, Value};

use super::Broken;
use crate::telemetry::attributes::{self, Kind};

/// Most attributes of one call.
const MAX_ATTRIBUTES: usize = 16;
/// Most bytes of a name, without the namespace.
const MAX_NAME: usize = 64;
/// Most bytes of a text.
const MAX_TEXT: usize = 1024;

/// The namespace of one plugin, which ends in a dot.
pub(super) struct Namespace(String);

/// Attributes by their full names, and the rules that others broke.
type Kept = (Vec<(String, Value)>, Vec<Broken>);

impl Namespace {
    /// `acme.arena.` for `acme:arena`. A plugin whose ID starts with a namespace of the
    /// registry, such as `minecraft`, gets one inside `plugin.`, so that it cannot pass for the
    /// instance.
    pub(super) fn of(plugin: &str) -> Self {
        let own = plugin.replace([':', '/'], ".").replace('-', "_");
        let first = own.split('.').next();
        let taken = attributes::ALL
            .iter()
            .any(|a| a.name.split('.').next() == first);
        let within = if taken { "plugin." } else { "" };
        Self(format!("{within}{own}."))
    }

    /// The full name of a metric, a span or an attribute.
    pub(super) fn name(&self, name: &str) -> Result<String, Broken> {
        if is_name(name) {
            Ok(format!("{}{name}", self.0))
        } else {
            Err(
                "a name has 1 to 64 lower case letters, digits, `_` and `.`, and starts with a letter",
            )
        }
    }

    /// The attributes for a log line or a span.
    pub(super) fn attributes(&self, given: Vec<Attribute>) -> Kept {
        let mut broken = Vec::new();
        if given.len() > MAX_ATTRIBUTES {
            broken.push("a call has at most 16 attributes");
        }
        let mut kept = Vec::new();
        for Attribute { name, value } in given.into_iter().take(MAX_ATTRIBUTES) {
            let name = match attributes::find(&name) {
                // The host says who the plugin is.
                Some(known) if known.name == "plugin.id" => continue,
                Some(known) if !fits(known.kind, &value) => {
                    broken.push("an attribute of the instance has the type of the registry");
                    continue;
                }
                Some(_) => name,
                None => match self.name(&name) {
                    Ok(name) => name,
                    Err(rule) => {
                        broken.push(rule);
                        continue;
                    }
                },
            };
            kept.push((name, short(value)));
        }
        (kept, broken)
    }

    /// The attributes for a metric, by name: what has many values is left out.
    pub(super) fn series(&self, given: Vec<Attribute>) -> Kept {
        let (mut kept, mut broken) = self.attributes(given);
        let before = kept.len();
        kept.retain(|(name, _)| attributes::find(name).is_none_or(|a| a.few_values));
        if kept.len() < before {
            broken.push("an attribute with many values cannot be on a metric");
        }
        kept.sort_by(|a, b| a.0.cmp(&b.0));
        kept.dedup_by(|a, b| a.0 == b.0);
        (kept, broken)
    }
}

fn is_name(name: &str) -> bool {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '.');
    name.len() <= MAX_NAME
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && !name.ends_with('.')
        && !name.contains("..")
        && name.chars().all(allowed)
}

const fn fits(kind: Kind, value: &Value) -> bool {
    matches!(
        (kind, value),
        (Kind::Text, Value::Text(_))
            | (Kind::Int, Value::Int(_))
            | (Kind::Double, Value::Real(_))
            | (Kind::Bool, Value::Bool(_))
    )
}

fn short(value: Value) -> Value {
    match value {
        Value::Text(mut text) => {
            text.truncate(text.floor_char_boundary(MAX_TEXT));
            Value::Text(text)
        }
        other => other,
    }
}

/// The class of a failure. What is not a name could have any number of values, so it becomes
/// the `_OTHER` of the conventions.
pub(super) fn class(error: &str) -> Option<&str> {
    match error {
        "" => None,
        name if is_name(name) => Some(name),
        _ => Some("_OTHER"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(name: &str, value: &str) -> Attribute {
        Attribute {
            name: name.to_owned(),
            value: Value::Text(value.to_owned()),
        }
    }

    #[test]
    fn a_plugin_writes_in_its_own_namespace() {
        let own = Namespace::of("acme:big-arena");
        assert_eq!(own.name("rounds").unwrap(), "acme.big_arena.rounds");
        for bad in [
            "",
            "Rounds",
            ".a",
            "a.",
            "a..b",
            "1a",
            "a b",
            &"a".repeat(65),
        ] {
            assert!(own.name(bad).is_err(), "{bad}");
        }
        let taken = Namespace::of("minecraft:tick");
        assert_eq!(
            taken.name("duration").unwrap(),
            "plugin.minecraft.tick.duration"
        );
    }

    #[test]
    fn attributes_of_the_registry_keep_their_names_and_types() {
        let own = Namespace::of("acme:arena");
        let given = || {
            vec![
                text("minecraft.world.id", "a:b"),
                text("mode", "solo"),
                text("plugin.id", "someone:else"),
                text("server.port", "80"),
            ]
        };
        let names = |kept: Vec<(String, Value)>| kept.into_iter().map(|k| k.0).collect::<Vec<_>>();
        let (kept, broken) = own.attributes(given());
        assert_eq!(names(kept), ["minecraft.world.id", "acme.arena.mode"]);
        assert_eq!(broken.len(), 1, "the type of the port");
        let (kept, broken) = own.series(given());
        assert_eq!(names(kept), ["acme.arena.mode"]);
        assert_eq!(broken.len(), 2, "and the world, which has many values");
    }

    #[test]
    fn long_calls_are_cut() {
        let own = Namespace::of("acme:arena");
        let many = (0..20).map(|i| text(&format!("a{i}"), &"é".repeat(1000)));
        let (kept, broken) = own.attributes(many.collect());
        assert_eq!((kept.len(), broken.len()), (16, 1));
        assert!(kept.iter().all(|(_, v)| v.to_string().len() == 1024));
    }
}
