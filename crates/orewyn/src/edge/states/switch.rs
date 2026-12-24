//! Moving a player of a proxy to another game instance on the same connection:
//! the new instance is asked first, then the client goes back to
//! configuration, which makes it forget the world that it was in
//! ([ADR i0268](../../../../docs/adr/i0268-switching-instances.md)).

use std::sync::Arc;
use std::time::Instant;

use tokio::task::JoinHandle;

use crate::model::{ClientInfo, ConnectionInfo, LoginDecision, LoginRequest, PlayerProfile, Text};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::StartConfiguration;
use crate::protocol::marker;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, frame_limit};
use crate::edge::rate::PacketBudget;
use crate::edge::states::control::Control;
use crate::edge::states::login::LoginSlot;
use crate::edge::states::{budget, client_info, configuration, world};

/// Where the player goes: the edge of a game instance that accepted them.
pub(crate) struct Next {
    pub(crate) ctx: Arc<EdgeContext>,
    /// Gives the place back if the player does not get there.
    pub(crate) slot: LoginSlot,
}

/// A login that waits for the game instance's answer. It is a task of its own:
/// when the connection ends first, the task still takes the answer and drops
/// it, which gives an accepted player's place back.
pub(crate) type Switching = JoinHandle<Result<Next, Text>>;

/// Asks the game instance `name` to take the player. The player plays on
/// until it answers. A second ask meanwhile is dropped.
pub(super) async fn ask(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    switching: &mut Option<Switching>,
    name: &str,
    (profile, connection): (&Profile, &ConnectionInfo),
) -> Result<(), EdgeError> {
    if switching.is_some() {
        return Ok(());
    }
    let why = match ctx.shared.game(name) {
        None => format!("There is no instance named {name} to move to."),
        Some(next) if std::ptr::eq(next.as_ref(), ctx) => format!("You are already on {name}."),
        Some(next) => {
            // ponytail: the client's cookies are asked for at login only, so
            // the new instance gets none. Upgrade path: ask in play (#719).
            let uuid = profile.id;
            let request = LoginRequest {
                profile: PlayerProfile {
                    uuid,
                    name: profile.name.clone(),
                },
                connection: connection.clone(),
                cookies: Vec::new(),
            };
            *switching = Some(tokio::spawn(async move {
                match next.link.login(request).await {
                    LoginDecision::Allow | LoginDecision::Route(_) => {
                        let slot = LoginSlot::new(&next.link, uuid);
                        Ok(Next { ctx: next, slot })
                    }
                    LoginDecision::Refuse(reason) => Err(reason),
                }
            }));
            return Ok(());
        }
    };
    world::message(io, &Text::plain(why)).await
}

/// The answer of the pending ask. Call it only while there is one.
pub(super) async fn answer(switching: &mut Option<Switching>) -> Result<Next, Text> {
    match switching {
        Some(asked) => asked
            .await
            .unwrap_or_else(|_| Err(Text::plain("You could not be moved."))),
        None => std::future::pending().await,
    }
}

/// Acts on the answer: a refused player hears why and stays.
pub(super) async fn take(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    control: &mut Control,
    answer: Result<Next, Text>,
) -> Result<Option<Next>, EdgeError> {
    match answer {
        Ok(next) => {
            // Its link may have ended since it answered.
            if !ctx.shared.is_linked(&next.ctx) {
                let why = Text::plain("The instance that you were moving to is gone.");
                return world::message(io, &why).await.map(|()| None);
            }
            control.leave(io).await?;
            Ok(Some(next))
        }
        Err(reason) => world::message(io, &reason).await.map(|()| None),
    }
}

/// Takes the client from play through configuration with the new game
/// instance's registries, and back to play.
pub(crate) async fn reconfigure(
    mut io: Io<marker::Play>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<Io<marker::Play>, EdgeError> {
    io.send(&StartConfiguration).await?;
    acknowledged(&mut io, ctx, info).await?;
    let io = io.into_state(frame_limit::CONFIGURATION);
    let io = configuration::begin(io, ctx, info).await?;
    configuration::finish(io, ctx, info).await
}

/// Reads play packets until the client has left play. What they say about the
/// world is for the old one; what they say about the client still counts, as it
/// does not say it again.
async fn acknowledged(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<(), EdgeError> {
    let timeout = ctx.settings.handshake_timeout;
    let per_second = ctx.settings.max_packets_per_second;
    let mut rate = PacketBudget::new(per_second, Instant::now());
    loop {
        let packet = io
            .recv(timeout, "configuration_acknowledged", budget::decode)
            .await?;
        if !rate.take(Instant::now()) {
            return Err(EdgeError::Flood { per_second });
        }
        match packet {
            Serverbound::ConfigurationAcknowledged(_) => return Ok(()),
            Serverbound::ClientInformation(c) => client_info::options(info, &c.information),
            Serverbound::CustomPayload(p) => {
                client_info::payload(info, p.channel.as_str(), &p.data);
            }
            _ => {}
        }
    }
}
