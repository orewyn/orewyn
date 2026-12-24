//! Moves a player to another instance, with cookies that it takes along.

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::clients::manage;

impl Ctx {
    /// Stores a cookie on a player's client. It stays through a transfer and
    /// until the player leaves the game. Another instance reads it with
    /// [`PlayerLogin::cookie`](crate::events::PlayerLogin::cookie). The player
    /// can read and change it.
    ///
    /// # Errors
    ///
    /// When the handle is stale, `key` is no identifier or `data` is over
    /// 5120 bytes.
    pub fn store_cookie(
        &mut self,
        player: PlayerHandle,
        key: &str,
        data: &[u8],
    ) -> Result<(), Error> {
        Ok(manage::store_cookie(player.to_wit(), key, data)?)
    }

    /// Sends a player to the instance at `host` and `port`, which must accept
    /// transfers (`allow-transfers`). Store the cookies first.
    ///
    /// # Errors
    ///
    /// When the handle is stale, or `host` or `port` is not one.
    pub fn transfer(&mut self, player: PlayerHandle, host: &str, port: u16) -> Result<(), Error> {
        Ok(manage::transfer(player.to_wit(), host, port.into())?)
    }

    /// Behind a proxy, moves a player to the game instance `instance` of its
    /// cluster without a reconnect. Store the cookies first. The call succeeds
    /// when the move is asked for; if the proxy cannot make it, it tells the
    /// player why and they stay.
    ///
    /// # Errors
    ///
    /// When the handle is stale or `instance` is not an instance name.
    pub fn send_to_instance(&mut self, player: PlayerHandle, instance: &str) -> Result<(), Error> {
        Ok(manage::send_to_instance(player.to_wit(), instance)?)
    }
}
