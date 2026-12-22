//! What `host:display` shows a client: the action bar, titles, boss bars
//! and particles
//! ([ADR 0118](../../../../docs/adr/0118-host-display.md)).

use loam_model::PlayerCommand;
use loam_protocol::generated::play::clientbound::{BossEvent, LevelParticles};
use loam_protocol::generated::play::clientbound::{
    ClearTitles, SetActionBarText, SetSubtitleText, SetTitleText, SetTitlesAnimation,
};
use loam_protocol::generated::types::{
    BossBarColor, BossBarFlags, BossBarOverlay, BossEventOperation, Particle, ParticleRandomization,
};
use loam_protocol::{Uuid, VarInt, marker};
use std::collections::BTreeSet;

use crate::error::EdgeError;
use crate::io::Io;
use crate::states::world::component;

/// Sends a display command; other commands are not for this module.
/// `bars` holds the boss bars the client shows.
pub(crate) async fn show(
    io: &mut Io<marker::Play>,
    bars: &mut BTreeSet<Uuid>,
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

/// `ponytail:` a particle that is unknown or takes options is dropped with a
/// warning. Upgrade path: the kernel reads the particle registry and the host
/// refuses the call, and a later `host:display` takes the options.
pub(crate) async fn particles(
    io: &mut Io<marker::Play>,
    name: &str,
    [x, y, z]: [f64; 3],
    [x_dist, y_dist, z_dist]: [f32; 3],
    count: u32,
) -> Result<(), EdgeError> {
    let Some(particle) = Particle::from_name(name) else {
        tracing::warn!("no particle `{name}` without options: not shown");
        return Ok(());
    };
    io.send(&LevelParticles {
        particle,
        override_limiter: false,
        always_show: false,
        x,
        y,
        z,
        x_dist,
        y_dist,
        z_dist,
        x_max_speed: 0.0,
        y_max_speed: 0.0,
        z_max_speed: 0.0,
        count: VarInt(i32::try_from(count).unwrap_or(i32::MAX)),
        randomization: ParticleRandomization::Default,
    })
    .await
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
