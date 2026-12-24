//! The wait for a player to accept the code of conduct.

use crate::model::ClientInfo;
use crate::protocol::generated::configuration::Serverbound;
use crate::protocol::generated::configuration::clientbound::CodeOfConduct;
use crate::protocol::marker;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::wait;

/// Shows the code of conduct, if there is one, and waits until the player
/// accepts it.
pub(crate) async fn wait(
    io: &mut Io<marker::Configuration>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<(), EdgeError> {
    let Some(conduct) = &ctx.settings.code_of_conduct else {
        return Ok(());
    };
    let Some(text) = conduct.text(&info.locale) else {
        return Ok(());
    };
    io.send(&CodeOfConduct { text: text.clone() }).await?;
    let limit = conduct.timeout;
    let accepted =
        |packet: &Serverbound| matches!(packet, Serverbound::AcceptCodeOfConduct(_)).then_some(());
    wait::answer(
        io,
        ctx,
        info,
        limit,
        "the code of conduct to be accepted",
        accepted,
    )
    .await
}
