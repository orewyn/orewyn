//! What a plugin allows and denies to single players (`host:permissions/write`), as a plugin
//! that manages permissions does.
//!
//! An entry is the name of a permission, such as `acme:command.warp`. One that ends in `*`
//! after a `:` or a `.` covers every permission that starts so. The entry that holds the most of
//! a name decides, and a denial goes before an allowance that holds as much, whichever plugin
//! set it. Where there is none, the operator level decides. `ctx.has_permission` gives the
//! answer.
//!
//! The entries last until the player leaves, so set them at each join.
//!
//! ```
//! use orewyn::permissions::Permissions;
//! use orewyn::prelude::*;
//!
//! fn guest(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let mut permissions = Permissions::new();
//!     permissions.allow("acme:command.warp");
//!     permissions.deny("fallow:command.*");
//!     ctx.set_permissions(player, &permissions)
//! }
//! # let _ = guest;
//! ```

use alloc::string::String;

/// The permissions that a plugin allows and denies to a player.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Permissions {
    allow: String,
    deny: String,
}

/// Adds a line. A name with a line break stays one name, which the host refuses.
fn add(list: &mut String, name: &str) {
    if !list.is_empty() {
        list.push('\n');
    }
    list.push_str(&name.replace(['\n', '\r'], " "));
}

impl Permissions {
    /// None: the operator level decides everything.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            allow: String::new(),
            deny: String::new(),
        }
    }

    /// Allows a permission, or those that a name with `*` covers.
    pub fn allow(&mut self, name: &str) -> &mut Self {
        add(&mut self.allow, name);
        self
    }

    /// Denies a permission, or those that a name with `*` covers.
    pub fn deny(&mut self, name: &str) -> &mut Self {
        add(&mut self.deny, name);
        self
    }

    /// Whether it allows and denies nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.allow.is_empty() && self.deny.is_empty()
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::Permissions;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::permissions::write;

    impl Ctx {
        /// Sets what this plugin allows and denies to a player, in place of what it said
        /// before. It applies after this tick's calls. Needs `host:permissions/write`.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the permission is missing or there are more than 4096
        /// names. Also when a name is not valid, or both allowed and denied.
        pub fn set_permissions(
            &mut self,
            player: PlayerHandle,
            permissions: &Permissions,
        ) -> Result<(), Error> {
            let Permissions { allow, deny } = permissions;
            Ok(write::set(player.to_wit(), allow, deny)?)
        }
    }
}
