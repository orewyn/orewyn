//! The view that plugins read: the worlds as the kernel last published them
//! ([ADR-0578](../../../../../docs/adr/ADR-0578-plugins-read-a-published-view.md)).
//!
//! A view is a [`Worlds`] of its own, whose tables are frozen and whose queue is the one of
//! the live worlds. So a handler reads it with the same code, takes no lock that the tick
//! takes, and what it writes reaches the kernel.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use arc_swap::ArcSwapOption;

use super::{Worlds, plugin_data, rays};
use crate::kernel::store::ComponentView;

mod memory;
mod reading;
pub(crate) use reading::Reading;

/// The longest name that a plugin is told something by.
const MAX_NAME: usize = 256;
/// The most names of one plugin that wait for its writes.
const MAX_WAITING: usize = 1024;

pub(super) fn checked_name(name: &str) -> Result<(), String> {
    if name.len() > MAX_NAME {
        return Err(format!("a name is at most {MAX_NAME} bytes"));
    }
    Ok(())
}

/// The newest view, and the plugins that keep one or wait for one.
#[derive(Debug, Default)]
pub(super) struct Books {
    latest: ArcSwapOption<Worlds>,
    readers: Mutex<Readers>,
}

#[derive(Debug, Default)]
struct Readers {
    /// The view that each plugin keeps, with the name to tell it when that view is taken.
    kept: BTreeMap<String, (Arc<Worlds>, String)>,
    /// The names that wait for the writes which are still in the queue.
    waiting: BTreeMap<String, BTreeSet<String>>,
    /// The names whose writes the kernel has taken, so the next view shows them.
    taken: BTreeMap<String, BTreeSet<String>>,
}

/// Declares the tables of [`Worlds`] once, for the freeze and for the comparison.
macro_rules! tables {
    ($($table:ident),+) => {
        /// A copy that holds what the tables hold now.
        pub(super) fn freeze(&self, number: u64) -> Worlds {
            Worlds {
                $($table: self.$table.freeze(),)+
                named: self.named.freeze(),
                targets: self.targets.freeze(),
                placed: self.placed.freeze(),
                loose: self.loose.freeze(),
                carts: self.carts.freeze(),
                handles: self.handles.clone(),
                default: self.default.clone(),
                limits: self.limits,
                queue: Arc::clone(&self.queue),
                folders: Arc::clone(&self.folders),
                old_chunks: Arc::clone(&self.old_chunks),
                progress: Arc::clone(&self.progress),
                biomes: Arc::clone(&self.biomes),
                storage: Arc::clone(&self.storage),
                paths: Arc::clone(&self.paths),
                senses: Arc::clone(&self.senses),
                timers: Arc::clone(&self.timers),
                tickets: Arc::clone(&self.tickets),
                critical: Arc::clone(&self.critical),
                number,
                books: Books::default(),
                flight: self.flight.freeze(),
            }
        }

        /// Whether no table changed since `view` was frozen.
        fn same(&self, view: &Self) -> bool {
            $(self.$table.same(&view.$table) &&)+
                self.named.same(&view.named)
                    && self.targets.same(&view.targets)
                    && self.placed.same(&view.placed)
                    && self.loose.same(&view.loose)
                    && self.carts.same(&view.carts)
                    && self.flight.same(&view.flight)
        }
    };
}

impl Worlds {
    tables!(
        dir,
        chunks,
        versions,
        fetched,
        registry,
        loot,
        facts,
        catalog,
        permissions,
        clocks,
        states,
        searchable,
        physics,
        items,
        carried,
        menus,
        entity_views,
        player_data,
        values,
        placeholders,
        components,
        progressed,
        folder_files,
        instance
    );

    /// The number of this view; a later view has a higher one.
    pub(crate) const fn view_number(&self) -> u64 {
        self.number
    }

    /// Publishes the worlds as they stand, when anything changed since the last view. The
    /// kernel thread calls it; a view that nobody holds any more is freed.
    pub(crate) fn publish_view(&self) {
        self.publish_progress();
        let last = self.books.latest.load();
        let number = match last.as_deref() {
            Some(view) if self.same(view) => return,
            Some(view) => view.number + 1,
            None => 1,
        };
        self.books.latest.store(Some(Arc::new(self.freeze(number))));
    }

    /// Takes the component store into the live worlds, for the next view.
    pub(crate) fn publish_components(&self, now: ComponentView) {
        if self.component_view().same(&now) {
            return;
        }
        if let Ok(mut held) = self.components.write() {
            *held = now;
        }
    }

    /// The components and entities that these worlds hold.
    pub(crate) fn component_view(&self) -> Arc<ComponentView> {
        self.components.share()
    }

    /// The newest view.
    pub(crate) fn latest_view(&self) -> Arc<Worlds> {
        if let Some(view) = self.books.latest.load_full() {
            return view;
        }
        // Before the first tick: `start` of a plugin reads what the instance was made with.
        Arc::new(self.freeze(0))
    }

    fn readers(&self) -> std::sync::MutexGuard<'_, Readers> {
        self.books
            .readers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The view that a handler of `plugin` reads: the one it keeps, else the newest.
    fn view_for(&self, plugin: &str) -> Arc<Worlds> {
        let kept = self.readers().kept.get(plugin).map(|k| Arc::clone(&k.0));
        kept.unwrap_or_else(|| self.latest_view())
    }

    /// Forgets the view that `plugin` keeps and what it waits for.
    pub(crate) fn drop_views(&self, plugin: &str) {
        let mut readers = self.readers();
        readers.kept.remove(plugin);
        readers.waiting.remove(plugin);
        readers.taken.remove(plugin);
    }

    /// Asks to be told when a view shows what `plugin` has written so far.
    ///
    /// # Errors
    ///
    /// A name that is too long, or too many that wait.
    pub(crate) fn after_applied(&self, plugin: &str, name: &str) -> Result<(), String> {
        checked_name(name)?;
        let mut readers = self.readers();
        let waiting = readers.waiting.entry(plugin.to_owned()).or_default();
        if waiting.len() >= MAX_WAITING && !waiting.contains(name) {
            return Err(format!("a plugin waits for at most {MAX_WAITING} names"));
        }
        waiting.insert(name.to_owned());
        Ok(())
    }

    /// The kernel took the queue: what waited for it shows in the next view.
    pub(super) fn writes_taken(&self) {
        let mut readers = self.readers();
        for (plugin, names) in std::mem::take(&mut readers.waiting) {
            readers.taken.entry(plugin).or_default().extend(names);
        }
    }

    /// Publishes the view of a tick, which shows what the kernel has taken and applied, and
    /// returns who to tell: each plugin with a name that waited for this view.
    pub(crate) fn publish_applied(&self) -> Vec<(String, String)> {
        self.flight.turn();
        self.publish_view();
        self.applied_shown();
        let taken = std::mem::take(&mut self.readers().taken);
        let each = |(plugin, names): (String, BTreeSet<String>)| {
            names.into_iter().map(move |name| (plugin.clone(), name))
        };
        taken.into_iter().flat_map(each).collect()
    }
}

impl plugin_data::NamedEntities {
    fn freeze(&self) -> Self {
        Self {
            wanted: AtomicBool::new(self.wanted.load(Ordering::Relaxed)),
            values: self.values.freeze(),
            tags: self.tags.freeze(),
        }
    }

    fn same(&self, view: &Self) -> bool {
        self.values.same(&view.values) && self.tags.same(&view.tags)
    }
}

impl rays::Targets {
    fn freeze(&self) -> Self {
        Self {
            wanted: AtomicBool::new(self.wanted.load(Ordering::Relaxed)),
            of: self.of.freeze(),
        }
    }

    fn same(&self, view: &Self) -> bool {
        self.of.same(&view.of)
    }
}

#[cfg(test)]
mod tests;
