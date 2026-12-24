//! Where a new player of a proxy goes: the proxy's plugins check the login
//! first and may name the game instance
//! ([ADR i0269](../../../../../docs/adr/i0269-plugins-on-a-proxy.md)).

use std::sync::Arc;

use super::cookies;
use super::slot::LoginSlot;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::model::{LoginDecision, LoginRequest, Text};
use crate::protocol::marker;

/// The game instance of a new player.
pub(super) struct Routed {
    /// Its edge.
    pub(super) ctx: Arc<EdgeContext>,
    /// The player's place on the proxy, until the connection ends. A
    /// standalone instance has none: its only kernel is the one of `ctx`.
    pub(super) place: Option<LoginSlot>,
}

/// Raises the login on the kernel of a proxy and picks the game instance. An
/// instance with no proxy kernel keeps `ctx`.
pub(super) async fn pick(
    io: &mut Io<marker::Login>,
    ctx: &Arc<EdgeContext>,
    request: &mut LoginRequest,
) -> Result<Routed, EdgeError> {
    let Some(proxy) = ctx.shared.proxy() else {
        return Ok(Routed {
            ctx: Arc::clone(ctx),
            place: None,
        });
    };
    cookies::ask(io, ctx, &proxy.wanted_cookies(), &mut request.cookies).await?;
    let decision = proxy.login(request.clone()).await;
    let name = &request.profile.name;
    if let LoginDecision::Refuse(reason) = decision {
        return Err(super::refused(io, name, &reason).await);
    }
    // Dropped on a refusal below, which gives the place back.
    let place = Some(LoginSlot::new(proxy, request.profile.uuid));
    let ctx = match decision {
        LoginDecision::Route(to) => {
            let Some(game) = ctx.shared.game(&to) else {
                tracing::warn!(
                    %name,
                    "a plugin sent the player to `{to}`, which is not a linked game instance"
                );
                let why = Text::plain(format!("There is no instance named {to} to join."));
                return Err(super::refused(io, name, &why).await);
            };
            game
        }
        _ => Arc::clone(ctx),
    };
    Ok(Routed { ctx, place })
}
