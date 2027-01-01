//! What plugins ask about nicknames
//! ([ADR-3541](../../../../../docs/adr/ADR-3541-a-nickname-is-the-name-that-others-get.md)).

use crate::model::is_player_name;
use orewyn_contracts::contracts::Handle;

use crate::kernel::store::EntityId;
use crate::kernel::worlds::{Op, Sender, Worlds};

/// What a plugin asked: `nickname` for the player `entity`, or `None` for none.
#[derive(Debug)]
pub(crate) struct NicknameAsk {
    pub(crate) plugin: String,
    pub(crate) entity: EntityId,
    pub(crate) nickname: Option<String>,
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
        let plugin = by.plugin.to_owned();
        let ask = NicknameAsk {
            plugin,
            entity,
            nickname,
        };
        self.push(by, Op::Nickname(ask))
    }
}
