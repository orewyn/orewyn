//! The login state: checks after the handshake, the player's name, the
//! online, forwarded or offline check, compression, and `login_finished`.

mod cookies;
mod forwarded;
mod online;
mod refusal;
mod route;
pub(crate) mod slot;

use std::net::IpAddr;
use std::sync::Arc;

use crate::model::{ConnectionInfo, LoginDecision, LoginRequest, PlayerProfile};
use crate::net::Admission;
use crate::net::auth::session::Profile;
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::generated::login::Serverbound;
use crate::protocol::generated::login::clientbound::{
    LoginDisconnect, LoginFinished, SetupCompression,
};
use crate::protocol::generated::types::{GameProfile, ProfileProperty};
use crate::protocol::{BoundedString, JsonText, PrefixedVec, Uuid, VarInt, marker};
use serde_json::Value;

use crate::edge::context::{Auth, EdgeContext};
use crate::edge::error::EdgeError;
use crate::edge::forwarding::Forwarded;
use crate::edge::io::{Io, frame_limit};
use crate::edge::states::external::{self, Relayed};
use crate::edge::text::{plain, translate};

/// Flag of `login_finished`: turn on compression.
const OPTION_COMPRESSION: i8 = 2;

use refusal::{access_reason, refusal, refused};
pub(crate) use slot::LoginSlot;

/// Where a login ends up.
pub(crate) enum Outcome {
    /// On a game instance, or on this instance.
    Game(Box<LoggedIn>),
    /// On an external instance of a proxy, which the proxy only carries.
    External(Box<Relayed>),
}

/// A player who finished login.
pub(crate) struct LoggedIn {
    /// The connection, now in the configuration state.
    pub io: Io<marker::Configuration>,
    /// Who the player is.
    pub profile: Profile,
    /// Where the player is, if a proxy said so.
    pub forwarded_ip: Option<IpAddr>,
    /// The player's place until play.
    pub slot: LoginSlot,
    /// The edge of the game instance that serves the player from here on.
    pub ctx: Arc<EdgeContext>,
    /// The player's place on a proxy, until the connection ends.
    pub place: Option<LoginSlot>,
}

/// Runs the login from the handshake to `login_acknowledged`.
pub(crate) async fn run(
    mut io: Io<marker::Login>,
    hello: &Intention,
    mut connection: ConnectionInfo,
    admission: Admission,
    ctx: &Arc<EdgeContext>,
) -> Result<Outcome, EdgeError> {
    if let Some(reason) = refusal(hello, admission, ctx) {
        return Err(disconnect(&mut io, reason).await);
    }
    // Before the key exchange and the session check, which are what a login costs.
    // Behind a proxy every player arrives from the proxy's address, so the budget per
    // address would be a budget for the whole instance.
    if !matches!(ctx.auth, Auth::Forwarded(_))
        && !ctx
            .shared
            .logins
            .allow(connection.remote_ip, std::time::Instant::now())
    {
        let reason = plain("You are logging in too often. Wait a moment and try again.");
        return Err(disconnect(&mut io, reason).await);
    }
    let timeout = ctx.settings.handshake_timeout;
    let Serverbound::Hello(start) = io.recv(timeout, "hello", Serverbound::decode).await? else {
        return Err(EdgeError::Unexpected("login packet before hello"));
    };
    let name = start.name.into_string();
    if !valid_name(&name) {
        return Err(disconnect(&mut io, plain("Invalid characters in username")).await);
    }
    let mut forwarded_ip = None;
    let profile = match &ctx.auth {
        Auth::Offline => Profile {
            id: crate::net::auth::offline_uuid(&name),
            name,
            properties: Vec::new(),
        },
        Auth::Online(service) => online::run(&mut io, name, service, ctx).await?,
        Auth::Forwarded(secret) => {
            let player = forwarded::run(&mut io, secret, ctx).await?;
            forwarded_ip = Some(player.address);
            connection.remote_ip = player.address;
            player.profile
        }
    };
    if let Some(refused) = ctx
        .settings
        .access
        .refusal(profile.id, connection.remote_ip)
    {
        tracing::info!(name = %profile.name, "login refused: {refused:?}");
        return Err(disconnect(&mut io, access_reason(refused)).await);
    }
    // The login event: plugins can refuse the player, and the kernel checks
    // the player limit. After the answer the player counts as logging in;
    // the edge ends that if the login does not reach play.
    // A proxy's plugins check first and may pick the game instance, whose
    // plugins check next.
    let mut request = LoginRequest {
        profile: PlayerProfile {
            uuid: profile.id,
            name: profile.name.clone(),
        },
        connection,
        cookies: Vec::new(),
    };
    let route::Routed { to, place } = route::pick(&mut io, ctx, &mut request).await?;
    let ctx = match to {
        route::To::Game(ctx) => ctx,
        route::To::External(to) => {
            let player = Forwarded::new(request.connection.remote_ip, profile);
            let relayed = external::join(io, ctx, hello, &player, to, place).await?;
            return Ok(Outcome::External(Box::new(relayed)));
        }
    };
    let wanted = ctx.link.wanted_cookies();
    cookies::ask(&mut io, &ctx, &wanted, &mut request.cookies).await?;
    // A game instance gets the cookies of its own plugins, not those of the proxy's.
    request.cookies.retain(|(name, _)| wanted.contains(name));
    if let LoginDecision::Refuse(reason) = ctx.link.login(request).await {
        return Err(refused(&mut io, &profile.name, &reason).await);
    }
    let slot = LoginSlot::new(&ctx.link, profile.id);
    let io = finish(io, wire_profile(&profile), ctx.session_id, &ctx).await?;
    Ok(Outcome::Game(Box::new(LoggedIn {
        io,
        profile,
        forwarded_ip,
        slot,
        ctx,
        place,
    })))
}

/// Vanilla's rule: at most 16 characters, none of them space or control.
pub(super) fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 16 && name.chars().all(|c| ('!'..='~').contains(&c))
}

/// Sends `login_disconnect`, ends the stream, and returns the error to end with.
pub(super) async fn disconnect(io: &mut Io<marker::Login>, reason: Value) -> EdgeError {
    let text = reason.to_string();
    if let Ok(reason) = JsonText::from_value(&reason) {
        let _ = io.send(&LoginDisconnect { reason }).await;
    }
    io.shutdown().await;
    EdgeError::Refused(text)
}

/// Sends `setup_compression` and `login_finished` and waits for the answer.
pub(super) async fn finish(
    mut io: Io<marker::Login>,
    profile: GameProfile,
    session_id: Uuid,
    ctx: &EdgeContext,
) -> Result<Io<marker::Configuration>, EdgeError> {
    let threshold = ctx.settings.compression;
    if let Some(t) = threshold {
        let threshold = VarInt(i32::try_from(t).unwrap_or(i32::MAX));
        io.send(&SetupCompression { threshold }).await?;
    }
    io.send(&LoginFinished {
        profile,
        session_id,
        options: if threshold.is_some() {
            OPTION_COMPRESSION
        } else {
            0
        },
    })
    .await?;
    let timeout = ctx.settings.handshake_timeout;
    match io
        .recv(timeout, "login_acknowledged", Serverbound::decode)
        .await?
    {
        Serverbound::LoginAcknowledged(_) => {}
        Serverbound::CookieResponse(_) | Serverbound::CustomQueryAnswer(_) => {
            let reason = translate("multiplayer.disconnect.unexpected_query_response", &[]);
            return Err(disconnect(&mut io, reason).await);
        }
        _ => {
            return Err(EdgeError::Unexpected(
                "login packet before login_acknowledged",
            ));
        }
    }
    // The client sent login_acknowledged uncompressed and compresses from now on.
    if let Some(t) = threshold {
        io.enable_compression(usize::try_from(t).unwrap_or(usize::MAX));
    }
    Ok(io.into_state(frame_limit::CONFIGURATION))
}

/// The signed `textures` property as plugins read it; empty without one.
pub(crate) fn signed_skin(p: &Profile) -> String {
    p.properties
        .iter()
        .filter(|q| q.name == "textures")
        .find_map(|q| Some(format!("{} {}", q.value, q.signature.as_ref()?)))
        .unwrap_or_default()
}

/// The profile in packet form. Values over a limit are cut, which only
/// happens if the session service breaks its own limits.
pub(crate) fn wire_profile(p: &Profile) -> GameProfile {
    let properties = p
        .properties
        .iter()
        .take(16)
        .map(|q| ProfileProperty {
            name: BoundedString::truncated(&q.name),
            value: BoundedString::truncated(&q.value),
            signature: q.signature.as_deref().map(BoundedString::truncated),
        })
        .collect();
    GameProfile {
        id: p.id,
        name: BoundedString::truncated(&p.name),
        properties: PrefixedVec::new(properties).unwrap_or_else(|_| PrefixedVec::empty()),
    }
}
