//! The particle calls of `host:display`.

use crate::kernel::Worlds;
use crate::model::PlayerCommand;
use crate::model::particles::{ParticleBatch, ParticleData};
use crate::plugin::contracts::ContractError;

use super::failed;

/// The most particles one call shows.
const MAX_PARTICLES: u32 = 1000;

/// Particles at `at`, spread by `spread` on each axis; all finite.
pub(in crate::plugin::host) fn particle(
    name: &str,
    at: [f64; 3],
    spread: [f64; 3],
    count: u32,
) -> Result<PlayerCommand, ContractError> {
    if !at.iter().chain(&spread).all(|v| v.is_finite()) {
        return Err(failed("a particle has a finite place and spread"));
    }
    if count > MAX_PARTICLES {
        return Err(failed(format!(
            "at most {MAX_PARTICLES} particles a call, not {count}"
        )));
    }
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a spread is an f32 on the wire"
    )]
    let spread = spread.map(|v| v as f32);
    Ok(PlayerCommand::Particle {
        name: name.strip_prefix("minecraft:").unwrap_or(name).to_owned(),
        position: at,
        spread,
        speed: 0.0,
        count,
    })
}

/// A batch whose block states exist: an ID past the registry would end the
/// client's connection.
pub(super) fn batch(worlds: &Worlds, bytes: &[u8]) -> Result<PlayerCommand, ContractError> {
    let batch = ParticleBatch::from_wire(bytes).map_err(failed)?;
    for style in &batch.styles {
        if let ParticleData::Block(state) = style.data {
            worlds.state_name(state).map_err(failed)?;
        }
    }
    Ok(PlayerCommand::Particles(batch))
}
