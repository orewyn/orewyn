//! The profiles of players, online or not (`host:profiles/lookup`): UUID, name and signed
//! skin. Needs the permission `host:profiles/read`.
//!
//! A lookup does not wait. It returns a [`Ticket`], and the answer arrives in a later tick at
//! `#[orewyn::profiled]`. The instance keeps answers for ten minutes. The skin of a player
//! who is online needs no lookup: it is in [`crate::clients::ClientInfo::skin`].
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::profiles::Profiled;
//!
//! fn greet(ctx: &mut Ctx, reply: &Profiled) {
//!     if let Ok(player) = &reply.result {
//!         ctx.info(&player.name);
//!     }
//! }
//! # let _ = greet;
//! ```

use alloc::string::String;

use orewyn_shared::world::profiles::{Answer, decode};

use crate::error::Error;
use crate::satchel::npc::Skin;

/// The name of the sender of an answer among the bus messages.
pub(crate) const SENDER: &str = "host:profiles";

/// The number of a lookup, to match it with its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ticket(pub u64);

/// A player's profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The UUID, with hyphens.
    pub id: String,
    /// The name as the profile writes it.
    pub name: String,
    /// The signed skin, ready for [`satchel::npc::Npc`](crate::satchel::npc::Npc); `None`
    /// for a player without one.
    pub skin: Option<Skin>,
}

/// Why a lookup gave no profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileError {
    /// No player has the name or the UUID.
    Unknown,
    /// The profile service did not answer. Try again later.
    Unavailable,
    /// The answer of the host is not one that this SDK reads.
    Invalid(Error),
}

/// The answer of a lookup of this copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profiled {
    /// The ticket that the lookup returned.
    pub ticket: Ticket,
    /// The profile, or why there is none.
    pub result: Result<Profile, ProfileError>,
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Profiled {
    let result = match decode(bytes) {
        Some(Answer::Found(f)) => Ok(Profile {
            id: f.id,
            name: f.name,
            skin: f.skin.map(|(value, signature)| Skin { value, signature }),
        }),
        Some(Answer::Unknown) => Err(ProfileError::Unknown),
        Some(Answer::Unavailable) => Err(ProfileError::Unavailable),
        None => Err(ProfileError::Invalid(Error::new(
            "the answer of the profile lookup is not valid",
        ))),
    };
    Profiled {
        ticket: Ticket(ticket),
        result,
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::profiles::lookup;

    impl Ctx {
        /// Asks for the profile of the player with this name.
        ///
        /// # Errors
        ///
        /// When the name is not one that a player can have, 8 lookups are open or the
        /// permission is missing.
        pub fn look_up_profile(&mut self, name: &str) -> Result<Ticket, Error> {
            Ok(Ticket(lookup::by_name(name)?))
        }

        /// Asks for the profile of the player with this UUID, with or without hyphens.
        ///
        /// # Errors
        ///
        /// As [`Ctx::look_up_profile`], for a text that is no UUID.
        pub fn look_up_profile_by_id(&mut self, id: &str) -> Result<Ticket, Error> {
            Ok(Ticket(lookup::by_uuid(id)?))
        }
    }
}
