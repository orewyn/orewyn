//! The particle calls of `host:display`.

use crate::kernel::Worlds;
use crate::model::PlayerCommand;
use crate::model::particles::{ParticleBatch, ParticleData};
use crate::plugin::contracts::ContractError;

use super::failed;

/// The most particles one call shows.
const MAX_PARTICLES: u32 = 1000;

/// `x y z dx dy dz`, all finite.
pub(super) fn particle(name: &str, at: &str, count: u32) -> Result<PlayerCommand, ContractError> {
    let bad = || failed(format!("`{at}` is not `x y z dx dy dz`"));
    let n: Vec<f64> = at
        .split_whitespace()
        .map(str::parse::<f64>)
        .collect::<Result<_, _>>()
        .map_err(|_| bad())?;
    let [x, y, z, dx, dy, dz] = n.as_slice() else {
        return Err(bad());
    };
    if !n.iter().all(|v| v.is_finite()) {
        return Err(bad());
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
    let spread = [*dx as f32, *dy as f32, *dz as f32];
    Ok(PlayerCommand::Particle {
        name: name.strip_prefix("minecraft:").unwrap_or(name).to_owned(),
        position: [*x, *y, *z],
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
