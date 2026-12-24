//! What `host:display` shows a client: the action bar, titles and boss bars,
//! and the system messages of the management protocol
//! ([ADR 0118](../../../../docs/adr/0118-host-display.md)).

use crate::model::{Message, PlayerCommand};
use crate::protocol::generated::play::clientbound::BossEvent;
use crate::protocol::generated::play::clientbound::{
    ClearTitles, SetActionBarText, SetSubtitleText, SetTitleText, SetTitlesAnimation, SystemChat,
};
use crate::protocol::generated::types::{
    BossBarColor, BossBarFlags, BossBarOverlay, BossEventOperation,
};
use crate::protocol::{Uuid, marker};
use std::collections::BTreeSet;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::{component, translatable};

/// Sends a display command; other commands are not for this module.
/// `bars` holds the boss bars the client shows.
pub(crate) async fn show(
    io: &mut Io<marker::Play>,
    bars: &mut BTreeSet<Uuid>,
    command: &PlayerCommand,
) -> Result<(), EdgeError> {
    match command {
        PlayerCommand::SystemMessage { message, overlay } => {
            system_chat(io, message, *overlay).await
        }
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
        PlayerCommand::BossBar {
            id,
            name,
            progress,
            color,
            notches,
        } => {
            let name = component(name)?;
            let (color, overlay) = (bar_color(color), overlay(*notches));
            let ops = if bars.insert(*id) {
                vec![BossEventOperation::Add {
                    name,
                    progress: *progress,
                    color,
                    overlay,
                    flags: BossBarFlags {
                        darken_screen: false,
                        play_music: false,
                        create_world_fog: false,
                    },
                }]
            } else {
                vec![
                    BossEventOperation::UpdateName { name },
                    BossEventOperation::UpdateProgress {
                        progress: *progress,
                    },
                    BossEventOperation::UpdateStyle { color, overlay },
                ]
            };
            for operation in ops {
                io.send(&BossEvent { id: *id, operation }).await?;
            }
            Ok(())
        }
        PlayerCommand::RemoveBossBar(id) => {
            if !bars.remove(id) {
                return Ok(());
            }
            io.send(&BossEvent {
                id: *id,
                operation: BossEventOperation::Remove,
            })
            .await
        }
        _ => Ok(()),
    }
}

fn bar_color(name: &str) -> BossBarColor {
    match name {
        "pink" => BossBarColor::Pink,
        "blue" => BossBarColor::Blue,
        "red" => BossBarColor::Red,
        "green" => BossBarColor::Green,
        "yellow" => BossBarColor::Yellow,
        "purple" => BossBarColor::Purple,
        _ => BossBarColor::White,
    }
}

fn overlay(notches: u8) -> BossBarOverlay {
    match notches {
        6 => BossBarOverlay::Notched6,
        10 => BossBarOverlay::Notched10,
        12 => BossBarOverlay::Notched12,
        20 => BossBarOverlay::Notched20,
        _ => BossBarOverlay::Progress,
    }
}

async fn system_chat(
    io: &mut Io<marker::Play>,
    message: &Message,
    overlay: bool,
) -> Result<(), EdgeError> {
    io.send(&SystemChat {
        content: translatable(message)?,
        overlay,
    })
    .await
}
