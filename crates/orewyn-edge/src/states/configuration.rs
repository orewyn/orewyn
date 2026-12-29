//! The configuration state: brand, server links, features, known packs,
//! registries, tags, then finish.

use crate::protocol::generated::configuration::Serverbound;
use crate::protocol::generated::configuration::clientbound::{
    CustomPayload, Disconnect, FinishConfiguration, SelectKnownPacks, ServerLinks,
    UpdateEnabledFeatures, UpdateTags,
};
use crate::protocol::generated::types::KnownPack;
use crate::protocol::{
    BoundedString, Identifier, PrefixedVec, RestBytes, TextComponent, VERSION_NAME, marker,
    write_str,
};

use crate::model::ClientInfo;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, frame_limit};
use crate::edge::registries::registry_tags;
use crate::edge::states::{client_info, pause_links};

/// The brand the client shows in its debug screen.
const BRAND: &str = "Orewyn";

/// Sends what configuration sends and returns the connection; what the
/// client says about itself goes into `info`. [`finish`] ends the state.
pub(crate) async fn begin(
    mut io: Io<marker::Configuration>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<Io<marker::Configuration>, EdgeError> {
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
            next(&mut io, ctx, info, "select_known_packs").await?
        {
            break p.packs;
        }
    };
    if !packs.iter().eq([&core]) {
        // ponytail: send the registry data itself, converted from the
        // extracted JSON to NBT, for clients without the core pack.
        let reason = format!("Orewyn needs the vanilla data of {VERSION_NAME}");
        return Err(disconnect(&mut io, &reason).await);
    }
    let packets = &ctx.sync.packets;
    match ctx.settings.tags.get() {
        // ponytail: framed for each client that joins after a reload. Upgrade path: frame the
        // new tags once, as those of the start are.
        Some(tags) => {
            let registries = packets
                .split_last()
                .map_or_else(Default::default, |(_, rest)| rest);
            io.send_framed(registries).await?;
            io.send(&UpdateTags {
                registries: registry_tags(&tags)?,
            })
            .await?;
        }
        None => io.send_framed(packets).await?,
    }
    Ok(io)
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
    io.send(&ServerLinks {
        links: pause_links::wire(links)?,
    })
    .await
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
    tracing::trace!(
        minecraft.packet.name = packet.name(),
        "configuration packet"
    );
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
