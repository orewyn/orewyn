//! What plugins ask about nicknames and skins
//! ([ADR-3541](../../../../../docs/adr/ADR-3541-a-nickname-is-the-name-that-others-get.md),
//! [ADR-3723](../../../../../docs/adr/ADR-3723-plugins-change-the-skin-that-others-see.md)).

use crate::model::{SignedSkin, is_player_name};
use orewyn_contracts::contracts::Handle;

use crate::kernel::store::EntityId;
use crate::kernel::worlds::{Op, Sender, Worlds};

/// The part of a profile that a plugin changes; `None` gives the player's own back.
#[derive(Debug)]
pub(crate) enum ProfileChange {
    Nickname(Option<String>),
    Skin(Option<SignedSkin>),
}

/// What a plugin asked about the player `entity`.
#[derive(Debug)]
pub(crate) struct ProfileAsk {
    pub(crate) plugin: String,
    pub(crate) entity: EntityId,
    pub(crate) change: ProfileChange,
}

impl Worlds {
    /// Why `player` cannot have the nickname `name`, if it cannot.
    pub(crate) fn nickname_refused(&self, player: EntityId, name: &str) -> Option<&'static str> {
        if !is_player_name(name) {
            return Some("a nickname is 1 to 16 visible ASCII characters");
        }
        let Ok(dir) = self.dir.read() else {
            return Some("the players cannot be read");
        };
        let mut others = dir.player_client.iter().filter(|(e, _)| **e != player);
        others
            .any(|(_, row)| {
                let nick = row.nickname.as_deref();
                let mut names = std::iter::once(row.name.as_str()).chain(nick);
                names.any(|taken| taken.eq_ignore_ascii_case(name))
            })
            .then_some("another player who is online has this name")
    }

    /// Asks to give `player` a nickname, or with `None` to take it away.
    ///
    /// # Errors
    ///
    /// A stale handle, a name that a client cannot show, or the account name or nickname
    /// of another player who is online.
    pub fn set_nickname(
        &self,
        by: &Sender<'_>,
        player: Handle,
        nickname: Option<String>,
    ) -> Result<(), String> {
        let entity = self.player(player)?;
        let refused = nickname.as_deref();
        if let Some(refused) = refused.and_then(|n| self.nickname_refused(entity, n)) {
            return Err(refused.to_owned());
        }
        self.ask_profile(by, entity, ProfileChange::Nickname(nickname))
    }

    /// Asks to show others `player` with `skin`, or with `None` with their own.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn set_skin(
        &self,
        by: &Sender<'_>,
        player: Handle,
        skin: Option<SignedSkin>,
    ) -> Result<(), String> {
        let entity = self.player(player)?;
        self.ask_profile(by, entity, ProfileChange::Skin(skin))
    }

    fn ask_profile(
        &self,
        by: &Sender<'_>,
        entity: EntityId,
        change: ProfileChange,
    ) -> Result<(), String> {
        let plugin = by.plugin.to_owned();
        let ask = ProfileAsk {
            plugin,
            entity,
            change,
        };
        self.push(by, Op::Profile(ask))
    }
}
