//! The configuration state: brand, features, known packs, registries,
//! tags, then finish.

use loam_protocol::generated::configuration::Serverbound;
use loam_protocol::generated::configuration::clientbound::{
    CustomPayload, Disconnect, FinishConfiguration, SelectKnownPacks, UpdateEnabledFeatures,
};
use loam_protocol::generated::types::KnownPack;
use loam_protocol::{
    BoundedString, Identifier, PrefixedVec, RestBytes, TextComponent, VERSION_NAME, marker,
    write_str,
};

use loam_model::ClientInfo;

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::client_info;

/// The brand the client shows in its debug screen.
const BRAND: &str = "loam";

/// Runs configuration and returns the connection in the play state, with
/// what the client said about itself.
pub(crate) async fn run(
    mut io: Io<marker::Configuration>,
    ctx: &EdgeContext,
) -> Result<(Io<marker::Play>, ClientInfo), EdgeError> {
    let mut info = ClientInfo::default();
    let mut brand = Vec::new();
    write_str(&mut brand, BRAND);
    io.send(&CustomPayload {
        channel: identifier("brand")?,
        data: RestBytes::new(brand).map_err(|_| EdgeError::Setup("brand".into()))?,
    })
    .await?;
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
        let reason = format!("Loam needs the vanilla data of {VERSION_NAME}");
        return Err(disconnect(&mut io, &reason).await);
    }
    for registry in &ctx.sync.registries {
        io.send(registry).await?;
    }
    io.send(&ctx.sync.tags).await?;
    io.send(&FinishConfiguration).await?;
    loop {
        if let Serverbound::FinishConfiguration(_) =
            next(&mut io, ctx, &mut info, "finish_configuration").await?
        {
            return Ok((io.into_state(), info));
        }
    }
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
    match &packet {
        Serverbound::ClientInformation(c) => client_info::options(info, &c.information),
        Serverbound::CustomPayload(p) => client_info::payload(info, p.channel.as_str(), &p.data),
        _ => {}
    }
    Ok(packet)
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
async fn disconnect(io: &mut Io<marker::Configuration>, reason: &str) -> EdgeError {
    let _ = io
        .send(&Disconnect {
            reason: TextComponent::plain(reason),
        })
        .await;
    io.shutdown().await;
    EdgeError::Refused(reason.to_owned())
}
