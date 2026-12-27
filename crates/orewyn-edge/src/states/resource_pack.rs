//! The offer of the instance's resource pack, after the code of conduct as in
//! vanilla.

use crate::model::ClientInfo;
use crate::protocol::generated::configuration::Serverbound;
use crate::protocol::generated::configuration::clientbound::ResourcePackPush;
use crate::protocol::generated::types::ResourcePackAction;
use crate::protocol::{TextComponent, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::{configuration, wait};

/// Offers the pack, if there is one, and waits until the client is done with
/// it. A player who declines a required pack is disconnected; any other
/// outcome lets them in, as in vanilla.
pub(crate) async fn offer(
    io: &mut Io<marker::Configuration>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<(), EdgeError> {
    let Some(pack) = &ctx.settings.resource_pack else {
        return Ok(());
    };
    io.send(&ResourcePackPush {
        id: pack.id,
        url: pack.url.clone(),
        hash: pack.hash.clone(),
        required: pack.required,
        prompt: pack.prompt.clone(),
    })
    .await?;
    let outcome = |packet: &Serverbound| match packet {
        // Accepted and downloaded are steps on the way; the rest are ends.
        Serverbound::ResourcePack(p) => (!matches!(
            p.action,
            ResourcePackAction::Accepted | ResourcePackAction::Downloaded
        ))
        .then_some(p.action),
        _ => None,
    };
    let action = wait::answer(
        io,
        ctx,
        info,
        pack.timeout,
        "the resource pack to be loaded",
        outcome,
    )
    .await?;
    if pack.required && action == ResourcePackAction::Declined {
        let shown = TextComponent::translated("multiplayer.requiredTexturePrompt.disconnect");
        return Err(configuration::disconnect_with(io, shown, "declined the resource pack").await);
    }
    Ok(())
}
