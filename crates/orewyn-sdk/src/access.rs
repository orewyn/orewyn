//! The operators, the bans and the whitelist (`host:access`).
//!
//! Reading needs the permission `host:access/read`, and changing needs
//! `host:access/write`. A change does what the built-in command does. It applies after
//! this tick's calls, so a read of the same call shows the lists before it.
//!
//! A player who is away is found by name with `ctx.find_listed_player`, then with
//! `ctx.look_up_profile` ([`crate::profiles`]).
//!
//! ```
//! use orewyn::access::Ban;
//! use orewyn::prelude::*;
//!
//! fn ban(ctx: &mut Ctx, name: &str) -> Result<(), orewyn::Error> {
//!     if let Some(player) = ctx.find_listed_player(name)? {
//!         let how = Ban { reason: "Griefing", ..Ban::default() };
//!         ctx.add_ban(player, name, &how)?;
//!     }
//!     Ok(())
//! }
//! # let _ = ban;
//! ```

use alloc::string::String;

use crate::Uuid;

/// An operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operator {
    /// The UUID.
    pub id: Uuid,
    /// The name.
    pub name: String,
    /// The operator level.
    pub level: u8,
    /// Whether they join a full instance.
    pub bypasses_player_limit: bool,
}

/// A banned player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannedPlayer {
    /// The UUID.
    pub id: Uuid,
    /// The name.
    pub name: String,
    /// Why.
    pub reason: String,
    /// Who gave the ban.
    pub source: String,
    /// When it ends, in ISO 8601, or `None` for never.
    pub expires: Option<String>,
}

/// A banned address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BannedAddress {
    /// The address.
    pub address: String,
    /// Why.
    pub reason: String,
    /// Who gave the ban.
    pub source: String,
    /// When it ends, in ISO 8601, or `None` for never.
    pub expires: Option<String>,
}

/// A player on the whitelist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The UUID.
    pub id: Uuid,
    /// The name.
    pub name: String,
}

/// How to ban. The default is vanilla's reason, the plugin's ID as the source and no end.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ban<'a> {
    /// Why, or empty for vanilla's reason.
    pub reason: &'a str,
    /// Who gives the ban, or empty for the plugin's ID.
    pub source: &'a str,
    /// When it ends, in ISO 8601 such as `2030-01-01T00:00:00Z`, or empty for never.
    pub expires: &'a str,
}

#[cfg(orewyn_worlds)]
mod calls;
