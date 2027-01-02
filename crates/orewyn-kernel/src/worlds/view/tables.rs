//! The tables of [`Worlds`], listed once: how a view takes them over, and what marks them.

use std::sync::Arc;

use super::super::{Worlds, advancements, mark};
use super::Books;

/// Declares the tables of [`Worlds`] once, for the freeze and for the publication.
macro_rules! tables {
    ($($table:ident),+) => {
        /// A copy that holds what the tables hold now.
        pub(in super::super) fn freeze(&self, number: u64) -> Worlds {
            self.copy(number, false)
        }

        /// The tables as a view gets them. A publication locks only those that changed.
        pub(super) fn copy(&self, number: u64, publication: bool) -> Worlds {
            Worlds {
                $($table: if publication {
                    self.$table.publish()
                } else {
                    self.$table.freeze()
                },)+
                scoreboard: Arc::clone(&self.scoreboard),
                storages: Arc::clone(&self.storages),
                handles: self.handles.clone(),
                default: self.default.clone(),
                limits: self.limits,
                queue: Arc::clone(&self.queue),
                signal: Arc::clone(&self.signal),
                folders: Arc::clone(&self.folders),
                old_chunks: Arc::clone(&self.old_chunks),
                progress: Arc::clone(&self.progress),
                names: Arc::clone(&self.names),
                swap: Arc::clone(&self.swap),
                storage: Arc::clone(&self.storage),
                paths: Arc::clone(&self.paths),
                senses: Arc::clone(&self.senses),
                ears: Arc::clone(&self.ears),
                timers: Arc::clone(&self.timers),
                tickets: Arc::clone(&self.tickets),
                critical: Arc::clone(&self.critical),
                tests: Arc::clone(&self.tests),
                mark: mark::Mark::default(),
                number,
                books: Books::default(),
            }
        }

        /// Whether a table changed since the last publication.
        pub(super) fn changed(&self) -> bool {
            $(self.$table.changed())||+
        }

        /// Marks these worlds at each change of a table or of a player's progress.
        pub(in super::super) fn with_mark(mut self) -> Self {
            let mark = self.mark.clone();
            $(self.$table.connect(&mark);)+
            self.progress = Arc::new(advancements::Progress::marking(&mark));
            mark.set();
            self
        }
    };
}

impl Worlds {
    tables!(
        reads,
        dir,
        forced,
        chunks,
        inhabited,
        versions,
        fetched,
        registry,
        loot,
        composters,
        facts,
        catalog,
        permissions,
        access,
        clocks,
        states,
        searchable,
        physics,
        items,
        maps,
        carried,
        menus,
        entity_views,
        player_data,
        values,
        placeholders,
        components,
        progressed,
        folder_files,
        instance,
        dialogs,
        named,
        targets,
        flight,
        ticks
    );
}
