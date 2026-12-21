//! What `host:display` shows a client: the action bar and titles
//! ([ADR 0117](../../../../docs/adr/0118-host-display.md)).

use loam_model::PlayerCommand;
use loam_protocol::generated::play::clientbound::{
    ClearTitles, SetActionBarText, SetSubtitleText, SetTitleText, SetTitlesAnimation,
};
use loam_protocol::marker;

use crate::error::EdgeError;
use crate::io::Io;
use crate::states::world::component;

/// Sends a display command; other commands are not for this module.
pub(crate) async fn show(
    io: &mut Io<marker::Play>,
    command: &PlayerCommand,
) -> Result<(), EdgeError> {
    match command {
        PlayerCommand::ActionBar(t) => {
            io.send(&SetActionBarText {
                text: component(t)?,
            })
            .await
        }
        PlayerCommand::Title {
            title,
            subtitle,
            times: [fade_in, stay, fade_out],
        } => {
            io.send(&SetTitlesAnimation {
                fade_in: *fade_in,
                stay: *stay,
                fade_out: *fade_out,
            })
            .await?;
            io.send(&SetSubtitleText {
                text: component(subtitle)?,
            })
            .await?;
            // The title comes last: it is what makes the client show both lines.
            io.send(&SetTitleText {
                text: component(title)?,
            })
            .await
        }
        PlayerCommand::ClearTitle => io.send(&ClearTitles { reset_times: true }).await,
        _ => Ok(()),
    }
}
