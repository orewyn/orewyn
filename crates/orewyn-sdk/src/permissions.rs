//! What a plugin allows and denies to single players (`host:permissions/write`), as a plugin
//! that manages permissions does, and the permissions that there are
//! (`host:permissions/read`).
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
use alloc::vec::Vec;

/// One named permission, as [`Ctx::declared_permissions`](crate::ctx::Ctx) lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// Its name, such as `acme:command.warp`.
    pub name: String,
    /// The operator level that has it by default, after `[commands.permissions]` of the
    /// config, or `None` when no level has it.
    pub level: Option<u8>,
    /// One line about it, or an empty string.
    pub description: String,
    /// The plugin that declares it, or `None` for one of Orewyn.
    pub plugin: Option<String>,
    /// Whether `name` is the regular expression of a family.
    pub pattern: bool,
}

/// What a player has of a family of permissions, as
/// [`Ctx::permission_values`](crate::ctx::Ctx) reads it. Each value is a name without the
/// fixed text that the expression starts with, up to its last `:` or `.`: `90m` for
/// `acme:deathban.90m`. A value that ends in `*` covers those that start so.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PermissionValues {
    /// Whether the player has every value that neither list names.
    pub all: bool,
    /// The values that the player has by name.
    pub allowed: Vec<String>,
    /// The values that the player is denied by name.
    pub denied: Vec<String>,
}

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
    use alloc::vec::Vec;

    use super::{Declared, PermissionValues, Permissions};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::permissions::{read, write};

    impl Ctx {
        /// Every named permission that there is, sorted by name: those that plugins
        /// declare, those of commands included, and those of Orewyn. Needs
        /// `host:permissions/read`.
        ///
        /// # Errors
        ///
        /// When the permission is missing.
        pub fn declared_permissions(&self) -> Result<Vec<Declared>, Error> {
            let rows = read::declared()?.into_iter();
            Ok(rows
                .map(|p| Declared {
                    name: p.name,
                    level: p.level,
                    description: p.description,
                    plugin: p.plugin,
                    pattern: p.pattern,
                })
                .collect())
        }

        /// What the player has of the permissions that `expression` declares, written as
        /// in the manifest that lists it: no loop over values. Needs
        /// `host:permissions/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the permission is missing or no plugin declares the
        /// expression.
        pub fn permission_values(
            &self,
            player: PlayerHandle,
            expression: &str,
        ) -> Result<PermissionValues, Error> {
            let read::PermissionValues {
                all,
                allowed,
                denied,
            } = read::values(player.to_wit(), expression)?;
            Ok(PermissionValues {
                all,
                allowed,
                denied,
            })
        }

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
