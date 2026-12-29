//! The tab list: the header and footer, and each player's entry.

#[cfg(orewyn_worlds)]
use alloc::vec::Vec;

use crate::text::Text;

/// What a plugin changes about one player's entry in the tab list. A field
/// that is not set stays as it is.
///
/// ```
/// use orewyn::prelude::*;
///
/// fn rank(ctx: &mut Ctx, admin: PlayerHandle) -> Result<(), Error> {
///     let entry = TabEntry::new().name(text!("[Admin] Ann").color("red")).order(10);
///     ctx.tab_entry(admin, &entry)
/// }
/// # let _ = rank;
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
// twin type: the SDK's `Text` and the instance's are different types
pub struct TabEntry {
    name: Option<Text>,
    order: Option<i32>,
    listed: Option<bool>,
}

impl TabEntry {
    /// An entry that changes nothing: setting it takes this plugin's change away.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The name in the list, in place of the player's own.
    #[must_use]
    pub fn name(mut self, name: Text) -> Self {
        self.name = Some(name);
        self
    }

    /// The place in the list: higher comes first. Vanilla's is 0.
    #[must_use]
    pub const fn order(mut self, order: i32) -> Self {
        self.order = Some(order);
        self
    }

    /// Whether the player shows in the list at all.
    #[must_use]
    pub const fn listed(mut self, listed: bool) -> Self {
        self.listed = Some(listed);
        self
    }

    /// The form `host:display/write` takes.
    #[cfg(orewyn_worlds)]
    pub(crate) fn to_wire(&self) -> Vec<u8> {
        let flags = u8::from(self.name.is_some())
            | u8::from(self.order.is_some()) << 1
            | u8::from(self.listed.is_some()) << 2;
        let mut out = Vec::from([flags]);
        if let Some(order) = self.order {
            out.extend_from_slice(&order.to_le_bytes());
        }
        out.extend(self.listed.map(u8::from));
        if let Some(name) = &self.name {
            out.extend_from_slice(&name.to_wire());
        }
        out
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::TabEntry;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::text::Text;
    use crate::world::host::display::write;

    impl Ctx {
        /// Sets the header and footer of one player's tab list. Both empty takes this
        /// plugin's away, which shows again what is under it: the header of
        /// [`Ctx::tab_header_all`], or that of the join.
        ///
        /// # Errors
        ///
        /// When the handle is stale or a text is longer than 32767 bytes.
        pub fn tab_header(
            &mut self,
            player: PlayerHandle,
            header: impl Into<Text>,
            footer: impl Into<Text>,
        ) -> Result<(), Error> {
            let (header, footer) = (header.into().to_wire(), footer.into().to_wire());
            Ok(write::tab_header(player.to_wit(), &header, &footer)?)
        }

        /// Sets the header and footer of every player's tab list, also of those who
        /// join later. Both empty takes this plugin's away.
        ///
        /// # Errors
        ///
        /// When a text is longer than 32767 bytes.
        pub fn tab_header_all(
            &mut self,
            header: impl Into<Text>,
            footer: impl Into<Text>,
        ) -> Result<(), Error> {
            let (header, footer) = (header.into().to_wire(), footer.into().to_wire());
            Ok(write::tab_header_all(&header, &footer)?)
        }

        /// Changes how everyone sees `player` in the tab list. It replaces what this
        /// plugin set before, and lasts until the player leaves or the plugin stops.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the name is longer than 32767 bytes.
        pub fn tab_entry(&mut self, player: PlayerHandle, entry: &TabEntry) -> Result<(), Error> {
            Ok(write::tab_entry(player.to_wit(), &entry.to_wire())?)
        }

        /// Changes how `viewer` alone sees `player` in the tab list, over what
        /// [`Ctx::tab_entry`] set.
        ///
        /// # Errors
        ///
        /// When a handle is stale or the name is longer than 32767 bytes.
        pub fn tab_entry_for(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
            entry: &TabEntry,
        ) -> Result<(), Error> {
            let entry = entry.to_wire();
            Ok(write::tab_entry_for(
                viewer.to_wit(),
                player.to_wit(),
                &entry,
            )?)
        }
    }
}
