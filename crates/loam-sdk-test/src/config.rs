//! The config of a run: the instance config of an admin, nothing more.

use std::fmt::Write as _;
use std::path::Path;

use crate::scenario::{Plan, world_ids};

/// A scope that a run puts the plugins at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeKind {
    /// One copy for the instance.
    Instance,
    /// One copy for each world.
    World,
    /// One copy for each region.
    Region,
}

impl ScopeKind {
    /// `instance`, `world` or `region`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Instance => "instance",
            Self::World => "world",
            Self::Region => "region",
        }
    }
}

/// The TOML of an instance with the plugins of `dir` at `scope`. Only the
/// 0.0.6 keys `regions.merge-buffer-sections` and `regions.split-delay-ticks`
/// differ from an admin's defaults
/// ([ADR 0091](../../../docs/adr/0091-how-the-harness-forces-regions-merges-and-splits.md)).
pub fn text(
    plan: &Plan,
    dir: &Path,
    ids: &[String],
    tested: &[String],
    scope: ScopeKind,
) -> String {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let worlds = world_ids(&plan.worlds);
    let mut out = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\nonline-mode = false\n\
         keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
         [worlds]\ndefault = {:?}\nview-distance = 2\n",
        worlds[0]
    );
    for w in &worlds {
        let _ = writeln!(out, "[worlds.{w:?}]\nspawn = [0.5, 64.0, 0.5]");
        if let Some(g) = &plan.generator {
            let _ = writeln!(out, "generator = {g:?}");
        }
    }
    out.push_str("[regions]\nmerge-buffer-sections = 1\nsplit-delay-ticks = 4\n");
    out.push_str("[plugin-reload]\npoll-ms = 100\ndebounce-ms = 50\nbudget-ms = 49\n");
    let _ = write!(
        out,
        "[plugins]\ndir = {:?}\ncache-dir = \"\"\n",
        dir.display().to_string()
    );
    for id in ids {
        let list: Vec<String> = worlds.iter().map(|w| format!("{w:?}")).collect();
        // Only the plugins under test change scope; the others stay at instance scope.
        let at = if tested.contains(id) {
            scope
        } else {
            ScopeKind::Instance
        };
        match at {
            ScopeKind::Instance => {
                let _ = writeln!(out, "[plugins.{id:?}]\nworlds = [{}]", list.join(", "));
            }
            _ => {
                let _ = writeln!(
                    out,
                    "[plugins.{id:?}]\nscope = {:?}\nworlds = [{}]",
                    at.name(),
                    list.join(", ")
                );
            }
        }
    }
    out
}
