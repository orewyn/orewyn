//! The configuration state: brand, server links, features, known packs,
//! registries, tags, then finish.

use crate::protocol::generated::configuration::Serverbound;
use crate::protocol::generated::configuration::clientbound::{
    CustomPayload, Disconnect, FinishConfiguration, SelectKnownPacks, ServerLinks,
    UpdateEnabledFeatures,
};
use crate::protocol::generated::types::{KnownLinkType, KnownPack, ServerLink};
use crate::protocol::{
    BoundedString, Either, Identifier, PrefixedVec, RestBytes, TextComponent, VERSION_NAME, marker,
    write_str,
};

use crate::model::ClientInfo;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, frame_limit};
use crate::edge::states::client_info;

/// The brand the client shows in its debug screen.
const BRAND: &str = "orewyn";

/// Sends what configuration sends and returns the connection, with what the
/// client said about itself. [`finish`] ends the state.
pub(crate) async fn begin(
    mut io: Io<marker::Configuration>,
    ctx: &EdgeContext,
) -> Result<(Io<marker::Configuration>, ClientInfo), EdgeError> {
    let mut info = ClientInfo::default();
    let mut brand = Vec::new();
    write_str(&mut brand, BRAND);
    io.send(&CustomPayload {
        channel: identifier("brand")?,
        data: RestBytes::new(brand).map_err(|_| EdgeError::Setup("brand".into()))?,
    })
    .await?;
    send_links(&mut io, &ctx.settings.server_links).await?;
    io.send(&UpdateEnabledFeatures {
        features: PrefixedVec::new(vec![identifier("vanilla")?])
            .map_err(|_| EdgeError::Setup("features".into()))?,
    })
    .await?;
    let core = core_pack();
    io.send(&SelectKnownPacks {
        packs: PrefixedVec::new(vec![core.clone()])
            .map_err(|_| EdgeError::Setup("packs".into()))?,
    })
    .await?;
    let packs = loop {
        if let Serverbound::SelectKnownPacks(p) =
            next(&mut io, ctx, &mut info, "select_known_packs").await?
        {
            break p.packs;
        }
    };
    if !packs.iter().eq([&core]) {
        // ponytail: send the registry data itself, converted from the
        // extracted JSON to NBT, for clients without the core pack.
        let reason = format!("orewyn needs the vanilla data of {VERSION_NAME}");
        return Err(disconnect(&mut io, &reason).await);
    }
    io.send_framed(&ctx.sync.packets).await?;
    Ok((io, info))
}

/// Ends configuration and returns the connection in the play state.
pub(crate) async fn finish(
    mut io: Io<marker::Configuration>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<Io<marker::Play>, EdgeError> {
    io.send(&FinishConfiguration).await?;
    loop {
        if let Serverbound::FinishConfiguration(_) =
            next(&mut io, ctx, info, "finish_configuration").await?
        {
            return Ok(io.into_state(frame_limit::PLAY));
        }
    }
}

/// Sends the links of the pause menu, if the instance has any.
async fn send_links(
    io: &mut Io<marker::Configuration>,
    links: &[(String, String)],
) -> Result<(), EdgeError> {
    if links.is_empty() {
        return Ok(());
    }
    let links = links
        .iter()
        .map(|(label, url)| ServerLink {
            label: link_label(label),
            url: BoundedString::truncated(url),
        })
        .collect();
    io.send(&ServerLinks {
        links: PrefixedVec::new(links).map_err(|_| EdgeError::Setup("server links".into()))?,
    })
    .await
}

/// A label the client translates, or the text as written.
fn link_label(label: &str) -> Either<KnownLinkType, TextComponent> {
    Either::Left(match label {
        "bug-report" => KnownLinkType::BugReport,
        "community-guidelines" => KnownLinkType::CommunityGuidelines,
        "support" => KnownLinkType::Support,
        "status" => KnownLinkType::Status,
        "feedback" => KnownLinkType::Feedback,
        "community" => KnownLinkType::Community,
        "website" => KnownLinkType::Website,
        "forums" => KnownLinkType::Forums,
        "news" => KnownLinkType::News,
        "announcements" => KnownLinkType::Announcements,
        other => return Either::Right(TextComponent::plain(other)),
    })
}

/// Waits for the next packet. The client's brand, channels and settings go
/// into `info`; the caller skips the packets it has no use for.
async fn next(
    io: &mut Io<marker::Configuration>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
    waiting_for: &'static str,
) -> Result<Serverbound, EdgeError> {
    let packet = io
        .recv(
            ctx.settings.handshake_timeout,
            waiting_for,
            Serverbound::decode,
        )
        .await?;
    tracing::trace!(packet = packet.name(), "configuration packet");
    note(info, &packet);
    Ok(packet)
}

/// Keeps what a packet says about the client.
pub(crate) fn note(info: &mut ClientInfo, packet: &Serverbound) {
    match packet {
        Serverbound::ClientInformation(c) => client_info::options(info, &c.information),
        Serverbound::CustomPayload(p) => client_info::payload(info, p.channel.as_str(), &p.data),
        _ => {}
    }
}

fn core_pack() -> KnownPack {
    KnownPack {
        namespace: BoundedString::truncated("minecraft"),
        id: BoundedString::truncated("core"),
        version: BoundedString::truncated(VERSION_NAME),
    }
}

fn identifier(path: &str) -> Result<Identifier, EdgeError> {
    Identifier::minecraft(path).map_err(|e| EdgeError::Setup(e.to_string()))
}

/// Sends the disconnect packet and returns the error to end with.
pub(crate) async fn disconnect(io: &mut Io<marker::Configuration>, reason: &str) -> EdgeError {
    disconnect_with(io, TextComponent::plain(reason), reason).await
}

/// [`disconnect`] with a text for the client that is not the one for the log.
pub(crate) async fn disconnect_with(
    io: &mut Io<marker::Configuration>,
    shown: TextComponent,
    logged: &str,
) -> EdgeError {
    let _ = io.send(&Disconnect { reason: shown }).await;
    io.shutdown().await;
    EdgeError::Refused(logged.to_owned())
}
