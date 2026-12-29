//! Moving a player of a proxy to another instance on the same connection: the
//! client is asked for the cookies that a game instance wants, the new instance
//! is asked to take the player, and then the client goes back to
//! configuration, which makes it forget the world that it was in
//! ([ADR-0294](../../../../docs/adr/ADR-0294-switching-instances.md),
//! [ADR-0298](../../../../docs/adr/ADR-0298-switching-to-external-instances.md)).

use std::sync::Arc;
use std::time::Instant;

use crate::model::{ClientInfo, ConnectionInfo, Text, Transition};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::StartConfiguration;
use crate::protocol::marker;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, frame_limit};
use crate::edge::rate::PacketBudget;
use crate::edge::states::control::Control;
use crate::edge::states::external;
use crate::edge::states::login::LoginSlot;
use crate::edge::states::{budget, client_info, world};

mod moves;
mod pending;
mod rescue;

pub(super) use moves::Moves;
pub(super) use pending::{Switching, start};

/// Where the player goes: an instance that accepted them.
pub(crate) enum Next {
    /// The edge of a game instance.
    Game {
        ctx: Arc<EdgeContext>,
        /// Gives the place back if the player does not get there.
        slot: LoginSlot,
        /// What the client sees, as the plugins of the proxy decided.
        transition: Transition,
    },
    /// An external instance, whose login waits for the client.
    External(Box<external::LoggedIn>),
}

impl Next {
    /// Whether the client stays in play on the way there.
    pub(crate) const fn seamless(&self) -> bool {
        !matches!(self.transition(), Transition::Screen)
    }

    pub(crate) const fn transition(&self) -> Transition {
        match self {
            Self::Game { transition, .. } => *transition,
            Self::External(_) => Transition::Screen,
        }
    }
}

/// A move of a player on a game instance. A second ask meanwhile is dropped.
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
    match start(ctx, ctx.game.as_deref(), name, profile, connection) {
        Ok(moving) => {
            for request in moving.requests() {
                io.send(&request).await?;
            }
            *switching = Some(moving);
            Ok(())
        }
        Err(why) => world::message(io, &why).await,
    }
}

/// The answer of the pending ask. Call it only while there is one.
pub(super) async fn answer(switching: &mut Option<Switching>) -> Result<Next, Text> {
    match switching {
        Some(asked) => (&mut asked.next)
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
            if let Next::Game { ctx: there, .. } = &next
                && !ctx.shared.is_linked(there)
            {
                let why = Text::plain("The instance that you were moving to is gone.");
                return world::message(io, &why).await.map(|()| None);
            }
            // A seamless move clears up once the next instance has the player.
            if !next.seamless() {
                control.leave(io).await?;
            }
            Ok(Some(next))
        }
        Err(reason) => world::message(io, &reason).await.map(|()| None),
    }
}

/// Takes the client out of play: it forgets its world and is in
/// configuration, where the next instance takes it.
pub(crate) async fn leave_play(
    mut io: Io<marker::Play>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<Io<marker::Configuration>, EdgeError> {
    io.send(&StartConfiguration).await?;
    acknowledged(&mut io, ctx, info).await?;
    Ok(io.into_state(frame_limit::CONFIGURATION))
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
