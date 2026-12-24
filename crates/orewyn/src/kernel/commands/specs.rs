//! The commands that a sender may run: the built-in ones and those of plugins.

use std::collections::BTreeMap;

use super::{CONSOLE_LEVEL, builtin};
use crate::kernel::tick::State;
use crate::model::command::CommandSpec;
use crate::plugin::Manifest;

impl State {
    pub(super) fn manifests(&self) -> impl Iterator<Item = &Manifest> {
        self.slots
            .iter()
            .filter(|s| s.on)
            .map(|s| &s.manifest)
            .chain(self.world_plugins.iter().map(|w| &w.manifest))
    }

    /// The level that each named permission needs: what the config says, or
    /// else the plugin's own default.
    pub(crate) fn permission_levels(&self) -> BTreeMap<String, u8> {
        let mut out: BTreeMap<String, u8> = self
            .manifests()
            .flat_map(|m| m.named_permissions.clone())
            .collect();
        for (name, level) in &self.commands.permissions {
            if let Some(l) = out.get_mut(name) {
                *l = *level;
            }
        }
        out
    }

    /// The commands that plugins add: one spec for each syntax, with the
    /// level that its sender needs now.
    pub(super) fn plugin_specs(&self) -> Vec<CommandSpec> {
        let levels = self.permission_levels();
        let mut out = Vec::new();
        for m in self.manifests() {
            for (name, c) in &m.commands {
                for s in &c.syntaxes {
                    let needed = s
                        .permission
                        .as_ref()
                        .map_or(0, |p| levels.get(p).copied().unwrap_or(CONSOLE_LEVEL));
                    out.push(CommandSpec {
                        name: name.clone(),
                        aliases: Vec::new(),
                        level: needed,
                        description: c.description.clone(),
                        syntaxes: vec![s.syntax.clone()],
                    });
                }
            }
        }
        out
    }

    /// The commands that a sender of a level may run, by name, each with the
    /// syntaxes that the level allows.
    pub(crate) fn specs(&self, level: u8) -> Vec<CommandSpec> {
        let builtins = builtin::ALL
            .iter()
            .filter(|b| !self.commands.disabled.contains(b.name))
            .map(builtin::Builtin::spec);
        let mut out: Vec<CommandSpec> = builtins
            .chain(self.plugin_commands.iter().cloned())
            .filter(|s| s.level <= level)
            .collect();
        // Stable, so the syntaxes of a command keep their order.
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out.dedup_by(|next, first| {
            let same = next.name == first.name;
            if same {
                first.syntaxes.append(&mut next.syntaxes);
            }
            same
        });
        out
    }
}
