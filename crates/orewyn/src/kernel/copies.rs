//! Region copies: one copy of each region-scope plugin for each region. A
//! copy starts when its region opens, carries its state across merges and
//! splits through the hooks, and ends when its region closes
//! ([ADR 0069](../../../docs/adr/0069-merge-and-split-hooks.md)).

use crate::model::{RegionKey, Section};
use crate::plugin::WorldSelect;

use crate::kernel::plugin::{Hook, ScopeContext};
use crate::kernel::region::Change;
use crate::kernel::slot::PluginSlot;
use crate::kernel::tick::State;

impl State {
    /// Brings the region copies in line with the changes of this tick.
    pub(crate) fn sync_copies(&mut self, changes: &[(String, Change)]) {
        for (world, change) in changes {
            match change {
                Change::Opened(k) => self.start_copies(world, *k),
                Change::Closed(k) => self.end_copies(world, *k),
                Change::Merged { into, from } => {
                    for f in from {
                        self.merge_copies(world, *into, *f);
                    }
                }
                Change::Split { from, into } => {
                    for (k, sections) in into {
                        self.split_copies(world, *from, *k, sections);
                    }
                }
            }
        }
    }

    fn context(&self, world: &str, key: RegionKey) -> ScopeContext {
        ScopeContext {
            scope: crate::plugin::Scope::Region,
            world: world.to_owned(),
            handle: self.handles.ensure_world(world),
            region: Some(key),
        }
    }

    /// Starts a copy of every region-scope plugin that is enabled in the world.
    fn start_copies(&mut self, world: &str, key: RegionKey) {
        let context = self.context(world, key);
        let mut skipped = Vec::new();
        for i in 0..self.world_plugins.len() {
            let Some(wp) = self.world_plugins.get(i) else {
                continue;
            };
            if !wp.on || wp.scope != crate::plugin::Scope::Region || !wp.select.selects(world) {
                continue;
            }
            let copies = self.slots.iter().filter(|s| s.world.is_some()).count();
            if copies >= self.cfg.max_copies {
                skipped.push(wp.manifest.id.to_string());
                continue;
            }
            match wp.factory.start(&context) {
                Ok(instance) => {
                    let id = wp.manifest.id.clone();
                    let mut slot = PluginSlot::new(wp.manifest.clone(), instance);
                    slot.world = Some(world.to_owned());
                    slot.region = Some(key);
                    slot.select = WorldSelect::Patterns(vec![world.to_owned()]);
                    let at = self.slots.partition_point(|s| {
                        (s.id(), s.world.as_deref(), s.region) < (&id, Some(world), Some(key))
                    });
                    self.slots.insert(at, slot);
                }
                Err(e) => {
                    tracing::error!(
                        plugin.id = %wp.manifest.id,
                        minecraft.world.id = %world,
                        minecraft.world.region.id = %key,
                        exception.message = %e,
                        "the copy did not start"
                    );
                }
            }
        }
        if !skipped.is_empty() {
            tracing::warn!(
                minecraft.world.id = %world,
                minecraft.world.region.id = %key,
                "`plugin-limits.max-copies` is {}; the region runs without a copy of {}",
                self.cfg.max_copies,
                skipped.join(", ")
            );
        }
    }

    /// Ends the copies of a region: the plugin state goes with them.
    fn end_copies(&mut self, world: &str, key: RegionKey) {
        self.slots.retain_mut(|s| {
            let ends = s.world.as_deref() == Some(world) && s.region == Some(key);
            if ends {
                s.instance.disabled();
            }
            !ends
        });
    }

    fn index_of(&self, id: &crate::plugin::PluginId, world: &str, key: RegionKey) -> Option<usize> {
        self.slots.iter().position(|s| {
            s.id() == id && s.world.as_deref() == Some(world) && s.region == Some(key)
        })
    }

    /// The plugins that have a copy in a region, in plugin-ID order.
    fn plugins_in(&self, world: &str, key: RegionKey) -> Vec<crate::plugin::PluginId> {
        self.slots
            .iter()
            .filter(|s| s.world.as_deref() == Some(world) && s.region == Some(key))
            .map(|s| s.id().clone())
            .collect()
    }

    /// B merged into A: `merge-out` on B, `merge-in` on A, then B's copy ends.
    fn merge_copies(&mut self, world: &str, into: RegionKey, from: RegionKey) {
        for id in self.plugins_in(world, from) {
            let (Some(b), Some(a)) = (
                self.index_of(&id, world, from),
                self.index_of(&id, world, into),
            ) else {
                continue;
            };
            if self.slots.get(b).is_some_and(|s| s.instance.has_hooks()) {
                let out = self
                    .slots
                    .get_mut(b)
                    .map(|s| s.instance.hook(&Hook::MergeOut));
                match out {
                    Some(Ok(state)) => {
                        if let Some(s) = self.slots.get_mut(a)
                            && let Err(e) = s.instance.hook(&Hook::MergeIn {
                                from,
                                state: &state,
                            })
                        {
                            tracing::warn!(
                                plugin.id = %id,
                                minecraft.world.id = %world,
                                exception.message = %e,
                                "merge-in failed; the copy lost its state"
                            );
                        }
                    }
                    Some(Err(e)) => {
                        tracing::warn!(
                            plugin.id = %id,
                            minecraft.world.id = %world,
                            minecraft.world.region.id = %from,
                            exception.message = %e,
                            "merge-out failed; its state is lost"
                        );
                    }
                    None => {}
                }
            }
        }
        self.end_copies(world, from);
    }

    /// A split into A and C: C's copy starts, `split-out` on A, `split-in` on C.
    fn split_copies(
        &mut self,
        world: &str,
        from: RegionKey,
        into: RegionKey,
        sections: &[Section],
    ) {
        self.start_copies(world, into);
        for id in self.plugins_in(world, into) {
            let (Some(c), Some(a)) = (
                self.index_of(&id, world, into),
                self.index_of(&id, world, from),
            ) else {
                continue;
            };
            if !self.slots.get(a).is_some_and(|s| s.instance.has_hooks()) {
                continue;
            }
            let out = self
                .slots
                .get_mut(a)
                .map(|s| s.instance.hook(&Hook::SplitOut { into, sections }));
            match out {
                Some(Ok(state)) => {
                    if let Some(s) = self.slots.get_mut(c)
                        && let Err(e) = s.instance.hook(&Hook::SplitIn {
                            from,
                            state: &state,
                        })
                    {
                        tracing::warn!(
                            plugin.id = %id,
                            minecraft.world.id = %world,
                            exception.message = %e,
                            "split-in failed; the copy starts empty"
                        );
                    }
                }
                Some(Err(e)) => {
                    tracing::warn!(
                        plugin.id = %id,
                        minecraft.world.id = %world,
                        minecraft.world.region.id = %from,
                        exception.message = %e,
                        "split-out failed; the new copy starts empty"
                    );
                }
                None => {}
            }
        }
    }
}
