//! The profiles of players, online or not (`host:profiles/lookup`): UUID, name and signed
//! skin. Needs the permission `host:profiles/read`.
//!
//! A lookup does not wait. It returns a [`Ticket`](crate::Ticket), and the answer arrives in a
//! later tick at `#[orewyn::profiled]`. The result is `None` when no player has the name or the
//! UUID. The result is an error when the profile service did not answer: try again later. The
//! instance keeps answers for ten minutes. The skin of a player who is online needs no lookup:
//! it is in [`crate::clients::ClientInfo::skin`].
//!
//! ```
//! use orewyn::prelude::*;
//! use orewyn::profiles::Profile;
//!
//! fn greet(ctx: &mut Ctx, reply: &Answer<Option<Profile>>) {
//!     if let Ok(Some(player)) = &reply.result {
//!         ctx.info(&player.name);
//!     }
//! }
//! # let _ = greet;
//! ```

use alloc::string::String;

use orewyn_shared::world::profiles::{Answer as Lookup, decode};

use crate::Uuid;
use crate::answer::Answer;
use crate::error::Error;
use crate::npcs::Skin;

/// The name of the sender of an answer among the host messages.
pub(crate) const SENDER: &str = "host:profiles";

/// A player's profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The UUID.
    pub id: Uuid,
    /// The name as the profile writes it.
    pub name: String,
    /// The signed skin, ready for [`Npc`](crate::npcs::Npc). It is `None`
    /// for a player without one.
    pub skin: Option<Skin>,
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Answer<Option<Profile>> {
    let result = match decode(bytes) {
        Some(Lookup::Found(f)) => Ok(Some(Profile {
            id: Uuid::sent(&f.id),
            name: f.name,
            skin: f.skin.map(|(value, signature)| Skin { value, signature }),
        })),
        Some(Lookup::Unknown) => Ok(None),
        Some(Lookup::Unavailable) => Err(Error::new("the profile service did not answer")),
        None => Err(Error::new("the answer of the profile lookup is not valid")),
    };
    Answer::new(ticket, result)
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::ToString;

    use crate::Uuid;
    use crate::answer::Ticket;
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

        /// Asks for the profile of the player with this UUID.
        ///
        /// # Errors
        ///
        /// As [`Ctx::look_up_profile`].
        pub fn look_up_profile_by_id(&mut self, id: Uuid) -> Result<Ticket, Error> {
            Ok(Ticket(lookup::by_uuid(&id.to_string())?))
        }
    }
}
