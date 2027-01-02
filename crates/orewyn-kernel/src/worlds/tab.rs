//! What plugins ask about the tab list.

use crate::model::{TabEntry, Text};
use orewyn_contracts::contracts::Handle;

use super::{Op, Sender, Worlds};
use crate::kernel::store::EntityId;

mod profiles;
pub(super) use profiles::ProfileAsk;
pub(crate) use profiles::ProfileChange;

/// One change of the tab list. A `viewer` of `None` is everyone.
#[derive(Debug)]
pub enum TabChange {
    /// The header and footer; both empty takes this plugin's away.
    Header {
        /// Who sees it.
        viewer: Option<EntityId>,
        /// Above the list.
        header: Text,
        /// Below the list.
        footer: Text,
    },
    /// The entry of one player; an entry that changes nothing takes this plugin's away.
    Entry {
        /// Who sees it.
        viewer: Option<EntityId>,
        /// Whose entry.
        target: EntityId,
        /// The fields that differ.
        entry: TabEntry,
    },
}

impl Worlds {
    /// Asks to change the header and footer of one player, or of everyone.
    ///
    /// # Errors
    ///
    /// A handle that is not a live player.
    pub fn tab_header(
        &self,
        by: &Sender<'_>,
        viewer: Option<Handle>,
        header: Text,
        footer: Text,
    ) -> Result<(), String> {
        let viewer = viewer.map(|v| self.player(v)).transpose()?;
        let change = TabChange::Header {
            viewer,
            header,
            footer,
        };
        self.push_tab(by, change)
    }

    /// Asks to change the entry of `target`, as one player sees it or as everyone does.
    ///
    /// # Errors
    ///
    /// A handle that is not a live player.
    pub fn tab_entry(
        &self,
        by: &Sender<'_>,
        viewer: Option<Handle>,
        target: Handle,
        entry: TabEntry,
    ) -> Result<(), String> {
        let change = TabChange::Entry {
            viewer: viewer.map(|v| self.player(v)).transpose()?,
            target: self.player(target)?,
            entry,
        };
        self.push_tab(by, change)
    }

    fn push_tab(&self, by: &Sender<'_>, change: TabChange) -> Result<(), String> {
        let plugin = by.plugin.to_owned();
        self.push(by, Op::Tab { plugin, change })
    }
}
