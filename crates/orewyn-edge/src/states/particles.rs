//! Particles for a client: one kind spread around a point, or a batch with
//! options ([ADR-0205](../../../../docs/adr/ADR-0205-particle-batches.md)).

use crate::model::PlayerCommand;
use crate::model::particles::{
    ParticleBatch, ParticleData, ParticleDot, ParticleStyle, VibrationTarget,
};
use crate::protocol::generated::play::clientbound::LevelParticles;
use crate::protocol::generated::types::{Particle, ParticleRandomization, PositionSource, Vec3d};
use crate::protocol::{Position, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::entity::object_id;

/// Shows the particles of a command.
pub(crate) async fn show(
    io: &mut Io<marker::Play>,
    command: PlayerCommand,
) -> Result<(), EdgeError> {
    match command {
        PlayerCommand::Particles(many) => batch(io, many).await,
        PlayerCommand::Particle {
            style,
            position,
            spread: by,
            speed,
            count,
        } => spread(io, &style, position, (by, speed), count).await,
        _ => Ok(()),
    }
}

/// Shows `count` particles of one kind, spread around a point. As vanilla's
/// `/particle`, force passes the client's limits but not `always_show`.
async fn spread(
    io: &mut Io<marker::Play>,
    style: &ParticleStyle,
    position: [f64; 3],
    (spread, speed): ([f32; 3], f32),
    count: u32,
) -> Result<(), EdgeError> {
    let Some(particle) = particle(style) else {
        unknown(&style.name);
        return Ok(());
    };
    let count = i32::try_from(count).unwrap_or(i32::MAX);
    let mut burst = packet(particle, style.force, position, spread, speed, count);
    burst.always_show = false;
    io.send(&burst).await
}

/// Shows a batch in one write. A kind whose name is unknown, or does not
/// take the options given, is left out with one warning.
async fn batch(io: &mut Io<marker::Play>, batch: ParticleBatch) -> Result<(), EdgeError> {
    let kinds: Vec<Option<(Particle, bool)>> = batch
        .styles
        .iter()
        .map(|s| {
            let particle = particle(s);
            if particle.is_none() {
                unknown(&s.name);
            }
            particle.map(|p| (p, s.force))
        })
        .collect();
    for dot in &batch.dots {
        if let Some(Some((particle, force))) = kinds.get(usize::from(dot.style)) {
            io.queue(&one(particle.clone(), *force, dot));
        }
    }
    io.flush().await
}

/// `ponytail:` the host does not know particle names, so a wrong one shows
/// up here. Upgrade path: the kernel reads the particle registry and the host
/// refuses the call.
fn unknown(name: &str) {
    tracing::warn!("no particle `{name}` with those options: not shown");
}

/// One particle. With a velocity the client takes a count of 0 to mean that
/// the spread is a direction and the speed its factor.
fn one(particle: Particle, force: bool, dot: &ParticleDot) -> LevelParticles {
    if dot.motion.iter().all(|v| *v == 0.0) {
        packet(particle, force, dot.position, [0.0; 3], 0.0, 1)
    } else {
        packet(particle, force, dot.position, dot.motion, 1.0, 0)
    }
}

fn packet(
    particle: Particle,
    force: bool,
    [x, y, z]: [f64; 3],
    [x_dist, y_dist, z_dist]: [f32; 3],
    speed: f32,
    count: i32,
) -> LevelParticles {
    LevelParticles {
        particle,
        override_limiter: force,
        always_show: force,
        x,
        y,
        z,
        x_dist,
        y_dist,
        z_dist,
        x_max_speed: speed,
        y_max_speed: speed,
        z_max_speed: speed,
        count: VarInt(count),
        randomization: ParticleRandomization::Default,
    }
}

/// One `trail` particle that flies from `from` to `target`.
pub(super) fn trail(from: [f64; 3], [x, y, z]: [f64; 3], bits: u32, ticks: u32) -> LevelParticles {
    let particle = Particle::Trail {
        target: Vec3d { x, y, z },
        color: color(bits),
        duration: varint(ticks),
    };
    packet(particle, false, from, [0.0; 3], 0.0, 1)
}

/// The wire keeps colours as `i32` bit patterns.
const fn color(bits: u32) -> i32 {
    bits.cast_signed()
}

fn varint(n: u32) -> VarInt {
    VarInt(i32::try_from(n).unwrap_or(i32::MAX))
}

/// The particle that a style names, if the name takes its options.
fn particle(style: &ParticleStyle) -> Option<Particle> {
    let name = style.name.as_str();
    match style.data {
        ParticleData::None => Particle::from_name(name),
        ParticleData::Dust { color: c, scale } => (name == "dust").then(|| Particle::Dust {
            color: color(c),
            scale,
        }),
        ParticleData::Transition { from, to, scale } => {
            (name == "dust_color_transition").then(|| Particle::DustColorTransition {
                from_color: color(from),
                to_color: color(to),
                scale,
            })
        }
        ParticleData::Tint(c) => tint(name, color(c)),
        ParticleData::Spell { color: c, power } => spell(name, color(c), power),
        ParticleData::Block(state) => block(name, varint(state)),
        ParticleData::Amount(amount) => match name {
            "dragon_breath" => Some(Particle::DragonBreath { power: amount }),
            "sculk_charge" => Some(Particle::SculkCharge { roll: amount }),
            _ => None,
        },
        ParticleData::Delay(ticks) => (name == "shriek").then(|| Particle::Shriek {
            delay: varint(ticks),
        }),
        ParticleData::Vibration { to, ticks } => {
            let destination = destination(to).filter(|_| name == "vibration")?;
            Some(Particle::Vibration {
                destination,
                arrival_in_ticks: varint(ticks),
            })
        }
        ParticleData::Trail {
            target: [x, y, z],
            color: c,
            ticks,
        } => (name == "trail").then(|| Particle::Trail {
            target: Vec3d { x, y, z },
            color: color(c),
            duration: varint(ticks),
        }),
    }
}

/// `None` for a block that no packet can name.
fn destination(to: VibrationTarget) -> Option<PositionSource> {
    Some(match to {
        VibrationTarget::Block([x, y, z]) => PositionSource::Block {
            pos: Position::new(x, y, z).ok()?,
        },
        VibrationTarget::Entity { id, y_offset } => PositionSource::Entity {
            entity_id: VarInt(object_id(id)),
            y_offset,
        },
    })
}

fn tint(name: &str, color: i32) -> Option<Particle> {
    match name {
        "entity_effect" => Some(Particle::EntityEffect { color }),
        "flash" => Some(Particle::Flash { color }),
        "tinted_leaves" => Some(Particle::TintedLeaves { color }),
        _ => None,
    }
}

fn spell(name: &str, color: i32, power: f32) -> Option<Particle> {
    match name {
        "effect" => Some(Particle::Effect { color, power }),
        "instant_effect" => Some(Particle::InstantEffect { color, power }),
        _ => None,
    }
}

fn block(name: &str, block_state: VarInt) -> Option<Particle> {
    match name {
        "block" => Some(Particle::Block { block_state }),
        "block_marker" => Some(Particle::BlockMarker { block_state }),
        "falling_dust" => Some(Particle::FallingDust { block_state }),
        "dust_pillar" => Some(Particle::DustPillar { block_state }),
        "block_crumble" => Some(Particle::BlockCrumble { block_state }),
        _ => None,
    }
}
