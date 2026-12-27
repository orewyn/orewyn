//! Sounds and block effects for a client
//! ([worlds](../../../../docs/design/worlds.md#sounds-and-block-effects)).

use crate::model::WorldEffect;
use crate::protocol::generated::play::clientbound::{BlockEvent, LevelEvent, Sound};
use crate::protocol::generated::types::SoundSource;
use crate::protocol::{IdOr, Position, VarInt, marker};
use orewyn_shared::world::behaviour::Effect;

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::particles::trail;

/// A sound packet gives its place in eighths of a block.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a position in a world fits, and a cast saturates"
)]
pub(super) fn eighths(v: f64) -> i32 {
    (v * 8.0) as i32
}

fn number(v: u32) -> VarInt {
    VarInt(i32::try_from(v).unwrap_or(0))
}

pub(crate) async fn effect(io: &mut Io<marker::Play>, heard: WorldEffect) -> Result<(), EdgeError> {
    let WorldEffect {
        pos: [x, y, z],
        at,
        effect,
        global,
        ..
    } = heard;
    let pos = Position::new(x, y, z).map_err(|e| EdgeError::Setup(e.to_string()))?;
    match effect {
        Effect::Level { event, data } => {
            io.send(&LevelEvent {
                event_type: event,
                pos,
                data,
                global,
            })
            .await
        }
        Effect::Particles { event } => {
            io.send(&LevelEvent {
                event_type: event,
                pos,
                data: 0,
                global,
            })
            .await
        }
        Effect::Sound(s) | Effect::Record(s) | Effect::PlayerSound(s) => {
            let source = match effect {
                Effect::PlayerSound(_) => SoundSource::Player,
                Effect::Record(_) => SoundSource::Record,
                _ => SoundSource::Block,
            };
            let [x, y, z] = at.map(eighths);
            io.send(&Sound {
                sound: IdOr::Id(i32::try_from(s.id).unwrap_or(0)),
                source,
                x,
                y,
                z,
                volume: s.volume,
                pitch: s.pitch,
                // The client picks among the variants of the sound by the seed.
                seed: i64::from(x ^ y.rotate_left(11) ^ z.rotate_left(22)),
            })
            .await
        }
        Effect::Trail {
            target,
            color,
            ticks,
        } => io.send(&trail(at, target, color, ticks)).await,
        Effect::Block {
            action,
            param,
            block,
        } => {
            io.send(&BlockEvent {
                pos,
                b0: action,
                b1: param,
                block: number(block),
            })
            .await
        }
    }
}
