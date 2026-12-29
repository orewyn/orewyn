//! The particle calls of `host:display`.

use crate::kernel::Worlds;
use crate::model::PlayerCommand;
use crate::model::item::{ItemStack, read_items};
use crate::model::particles::{ParticleBatch, ParticleData, ParticleStyle};
use crate::plugin::contracts::ContractError;

use super::failed;

/// The most particles one call of `particle` shows.
const MAX_PARTICLES: u32 = 1000;

/// The most one burst shows: what a client keeps of one layer at once. A client
/// loops over the count, so a higher one only stalls it.
const MAX_BURST: u32 = 16384;

/// A centre and what spreads the particles around it; all finite.
fn at_most(max: u32, numbers: &[f64], count: u32) -> Result<(), ContractError> {
    if !numbers.iter().all(|v| v.is_finite()) {
        return Err(failed("a particle has a finite place, spread and speed"));
    }
    if count > max {
        return Err(failed(format!(
            "at most {max} particles a call, not {count}"
        )));
    }
    Ok(())
}

/// Particles at `at`, spread by `spread` on each axis.
pub(in crate::plugin::host) fn particle(
    name: &str,
    at: [f64; 3],
    spread: [f64; 3],
    count: u32,
) -> Result<PlayerCommand, ContractError> {
    let [x, y, z] = at;
    let [dx, dy, dz] = spread;
    at_most(MAX_PARTICLES, &[x, y, z, dx, dy, dz], count)?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a spread is an f32 on the wire"
    )]
    let spread = spread.map(|v| v as f32);
    Ok(PlayerCommand::Particle {
        style: ParticleStyle::plain(name),
        position: at,
        spread,
        speed: 0.0,
        count,
    })
}

/// One packet of the particle that `kind` describes: a batch with one kind and
/// no particle, whose origin is the centre.
pub(in crate::plugin::host) fn burst(
    worlds: &Worlds,
    kind: &[u8],
    spread: [f32; 3],
    speed: f32,
    count: u32,
) -> Result<PlayerCommand, ContractError> {
    let read = |bytes: &[u8]| item(worlds, bytes);
    let (position, mut styles) = ParticleBatch::kind_from_wire(kind, &read).map_err(failed)?;
    let [dx, dy, dz] = spread.map(f64::from);
    at_most(MAX_BURST, &[dx, dy, dz, f64::from(speed)], count)?;
    if speed < 0.0 {
        return Err(failed("a particle speed is not negative"));
    }
    existing(worlds, &styles)?;
    let style = styles.pop().ok_or_else(|| failed("no particle"))?;
    Ok(PlayerCommand::Particle {
        style,
        position,
        spread,
        speed,
        count,
    })
}

/// The one item of an item particle.
fn item(worlds: &Worlds, bytes: &[u8]) -> Result<ItemStack, String> {
    let data = worlds.item_data().unwrap_or_default();
    let entries = read_items(&data, bytes, None)?;
    let stack = entries.into_iter().find_map(|(_, stack)| stack);
    stack.ok_or_else(|| "an item particle needs an item".to_owned())
}

/// A block state ID past the registry would end the client's connection.
fn existing(worlds: &Worlds, styles: &[ParticleStyle]) -> Result<(), ContractError> {
    for style in styles {
        if let ParticleData::Block(state) = style.data {
            worlds.state_name(state).map_err(failed)?;
        }
    }
    Ok(())
}

/// A batch whose block states exist.
pub(super) fn batch(worlds: &Worlds, bytes: &[u8]) -> Result<PlayerCommand, ContractError> {
    let batch = ParticleBatch::from_wire(bytes, &|held| item(worlds, held)).map_err(failed)?;
    existing(worlds, &batch.styles)?;
    Ok(PlayerCommand::Particles(batch))
}
