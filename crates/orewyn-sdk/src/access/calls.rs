//! The calls of [`crate::access`].

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{Ban, BannedAddress, BannedPlayer, Listed, Operator};
use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::access::{read, write};

/// The entries of a list, `N` fields each.
fn entries<const N: usize, T>(text: &str, entry: impl Fn([String; N]) -> T) -> Vec<T> {
    let fields: Vec<&str> = text.split('\0').collect();
    let (whole, _) = fields.as_chunks::<N>();
    whole
        .iter()
        .map(|c| entry(c.map(ToString::to_string)))
        .collect()
}

fn end(expires: String) -> Option<String> {
    (!expires.is_empty()).then_some(expires)
}

impl Ctx {
    /// The operators, by name. Needs `host:access/read`, as every read here.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn operators(&self) -> Result<Vec<Operator>, Error> {
        Ok(entries(
            &read::operators()?,
            |[id, name, level, bypasses]| Operator {
                id: Uuid::sent(&id),
                name,
                level: level.parse().unwrap_or(0),
                bypasses_player_limit: bypasses == "true",
            },
        ))
    }

    /// The banned players, by name. A ban that has ended is not there.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn banned_players(&self) -> Result<Vec<BannedPlayer>, Error> {
        Ok(entries(
            &read::bans()?,
            |[id, name, reason, source, expires]| BannedPlayer {
                id: Uuid::sent(&id),
                name,
                reason,
                source,
                expires: end(expires),
            },
        ))
    }

    /// The banned addresses.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn banned_addresses(&self) -> Result<Vec<BannedAddress>, Error> {
        Ok(entries(
            &read::ip_bans()?,
            |[address, reason, source, expires]| BannedAddress {
                address,
                reason,
                source,
                expires: end(expires),
            },
        ))
    }

    /// The players on the whitelist, by name.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn whitelist(&self) -> Result<Vec<Listed>, Error> {
        Ok(entries(&read::whitelist()?, |[id, name]| Listed {
            id: Uuid::sent(&id),
            name,
        }))
    }

    /// Whether the whitelist is on.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn whitelist_on(&self) -> Result<bool, Error> {
        Ok(read::whitelist_on()?)
    }

    /// The player of this name, who can be away. A list gives them, and in offline
    /// mode the name does. For `None`, ask [`Ctx::look_up_profile`].
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn find_listed_player(&self, name: &str) -> Result<Option<Uuid>, Error> {
        let id = read::find(name)?;
        Ok((!id.is_empty()).then(|| Uuid::sent(&id)))
    }

    /// The address that the player online with this name connected from, or `None` if
    /// nobody online has the name.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn player_address(&self, name: &str) -> Result<Option<String>, Error> {
        let address = read::address(name)?;
        Ok((!address.is_empty()).then_some(address))
    }

    /// Makes a player an operator, of the config's level for `None`. Needs
    /// `host:access/write`, as every change here.
    ///
    /// # Errors
    ///
    /// When the level or the name is not valid, or the permission is missing.
    pub fn add_operator(&mut self, id: Uuid, name: &str, level: Option<u8>) -> Result<(), Error> {
        let level = level.unwrap_or(0).into();
        Ok(write::op(&id.to_string(), name, level)?)
    }

    /// Takes the operator status of the player with this name.
    ///
    /// # Errors
    ///
    /// When the name is not valid or the permission is missing.
    pub fn remove_operator(&mut self, name: &str) -> Result<(), Error> {
        Ok(write::deop(name)?)
    }

    /// Bans a player and disconnects them.
    ///
    /// # Errors
    ///
    /// When the name or the end is not valid, or the permission is missing.
    pub fn add_ban(&mut self, id: Uuid, name: &str, how: &Ban<'_>) -> Result<(), Error> {
        Ok(write::ban(
            &id.to_string(),
            name,
            how.reason,
            how.source,
            how.expires,
        )?)
    }

    /// Lifts the ban of the player with this name.
    ///
    /// # Errors
    ///
    /// When the name is not valid or the permission is missing.
    pub fn remove_ban(&mut self, name: &str) -> Result<(), Error> {
        Ok(write::pardon(name)?)
    }

    /// Bans an address, or that of the player online with this name, and
    /// disconnects everyone who uses it.
    ///
    /// # Errors
    ///
    /// When the target or the end is not valid, or the permission is missing.
    pub fn add_address_ban(&mut self, target: &str, how: &Ban<'_>) -> Result<(), Error> {
        Ok(write::ban_ip(target, how.reason, how.source, how.expires)?)
    }

    /// Lifts the ban of an address.
    ///
    /// # Errors
    ///
    /// When it is no address or the permission is missing.
    pub fn remove_address_ban(&mut self, address: &str) -> Result<(), Error> {
        Ok(write::pardon_ip(address)?)
    }

    /// Puts a player on the whitelist.
    ///
    /// # Errors
    ///
    /// When the name is not valid or the permission is missing.
    pub fn add_to_whitelist(&mut self, id: Uuid, name: &str) -> Result<(), Error> {
        Ok(write::whitelist_add(&id.to_string(), name)?)
    }

    /// Takes the player with this name off the whitelist.
    ///
    /// # Errors
    ///
    /// When the name is not valid or the permission is missing.
    pub fn remove_from_whitelist(&mut self, name: &str) -> Result<(), Error> {
        Ok(write::whitelist_remove(name)?)
    }

    /// Turns the whitelist on or off, until the instance stops.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn set_whitelist(&mut self, on: bool) -> Result<(), Error> {
        Ok(write::set_whitelist(on)?)
    }

    /// Reads `whitelist.json` again, at once.
    ///
    /// # Errors
    ///
    /// When the file cannot be read or the permission is missing.
    pub fn reload_whitelist(&mut self) -> Result<(), Error> {
        Ok(write::reload_whitelist()?)
    }
}
