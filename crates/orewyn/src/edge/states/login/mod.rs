//! The login state: checks after the handshake, the player's name, the
//! online, forwarded or offline check, compression, and `login_finished`.

mod cookies;
mod forwarded;
mod online;
pub(crate) mod slot;

use std::net::IpAddr;

use crate::model::access::Refusal;
use crate::model::{ConnectionInfo, LoginDecision, LoginRequest, PlayerProfile};
use crate::net::Admission;
use crate::net::auth::session::Profile;
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::generated::login::Serverbound;
use crate::protocol::generated::login::clientbound::{
    LoginDisconnect, LoginFinished, SetupCompression,
};
use crate::protocol::generated::types::{GameProfile, Intent, ProfileProperty};
use crate::protocol::{
    BoundedString, JsonText, PROTOCOL_VERSION, PrefixedVec, VERSION_NAME, VarInt, marker,
};
use serde_json::Value;

use crate::edge::context::{Auth, EdgeContext};
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, frame_limit};
use crate::edge::text::{component, plain, translate};

/// Flag of `login_finished`: turn on compression.
const OPTION_COMPRESSION: i8 = 2;

pub(crate) use slot::LoginSlot;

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
}

/// Runs the login from the handshake to `login_acknowledged`.
pub(crate) async fn run(
    mut io: Io<marker::Login>,
    hello: &Intention,
    mut connection: ConnectionInfo,
    admission: Admission,
    ctx: &EdgeContext,
) -> Result<LoggedIn, EdgeError> {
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
    let cookies = cookies::ask(&mut io, ctx).await?;
    let request = LoginRequest {
        profile: PlayerProfile {
            uuid: profile.id,
            name: profile.name.clone(),
        },
        connection,
        cookies,
    };
    if let LoginDecision::Refuse(reason) = ctx.link.login(request).await {
        tracing::info!(name = %profile.name, "login refused: {}", reason.to_plain());
        return Err(disconnect(&mut io, component(&reason)).await);
    }
    let slot = LoginSlot::new(&ctx.link, profile.id);
    let (io, profile) = finish(io, profile, ctx).await?;
    Ok(LoggedIn {
        io,
        profile,
        forwarded_ip,
        slot,
    })
}

/// Vanilla's message for a ban or the whitelist.
fn access_reason(refused: Refusal) -> Value {
    match refused {
        Refusal::Banned(why) => translate("multiplayer.disconnect.banned.reason", &[&why]),
        Refusal::BannedAddress(why) => {
            translate("multiplayer.disconnect.banned_ip.reason", &[&why])
        }
        Refusal::NotWhitelisted => translate("multiplayer.disconnect.not_whitelisted", &[]),
    }
}

/// Why the client may not log in, checked before hello as vanilla does.
fn refusal(hello: &Intention, admission: Admission, ctx: &EdgeContext) -> Option<Value> {
    if let Admission::Refused(reason) = admission {
        return Some(plain(reason));
    }
    if hello.protocol_version.0 != PROTOCOL_VERSION {
        let key = if hello.protocol_version.0 < 754 {
            "multiplayer.disconnect.outdated_client"
        } else {
            "multiplayer.disconnect.incompatible"
        };
        return Some(translate(key, &[VERSION_NAME]));
    }
    if hello.intention == Intent::Transfer && !ctx.settings.access.live().accept_transfers() {
        return Some(translate("multiplayer.disconnect.transfers_disabled", &[]));
    }
    None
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

async fn finish(
    mut io: Io<marker::Login>,
    profile: Profile,
    ctx: &EdgeContext,
) -> Result<(Io<marker::Configuration>, Profile), EdgeError> {
    let threshold = ctx.settings.compression;
    if let Some(t) = threshold {
        let threshold = VarInt(i32::try_from(t).unwrap_or(i32::MAX));
        io.send(&SetupCompression { threshold }).await?;
    }
    io.send(&LoginFinished {
        profile: wire_profile(&profile),
        session_id: ctx.session_id,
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
    Ok((io.into_state(frame_limit::CONFIGURATION), profile))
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
