//! The packet of an explosion, with the particles and the sound that vanilla gives it.

use crate::protocol::generated::play::clientbound::Explode;
use crate::protocol::generated::types::{
    ExplosionParticle, Particle, Vec3d, WeightedExplosionParticle,
};
use crate::protocol::{IdOr, VarInt};

/// Vanilla's radius from which an explosion that takes blocks shows the large cloud.
const LARGE: f32 = 2.0;

/// The explosion at `center` that took `blocks` positions.
pub(super) fn explosion(center: [f64; 3], radius: f32, blocks: u32, sound: u32) -> Explode {
    let [x, y, z] = center;
    let cloud = if radius < LARGE {
        Particle::Explosion
    } else {
        Particle::ExplosionEmitter
    };
    let thrown = |particle, scaling| WeightedExplosionParticle {
        particle: ExplosionParticle {
            particle,
            scaling,
            speed: 1.0,
        },
        weight: VarInt(1),
    };
    Explode {
        center: Vec3d { x, y, z },
        radius,
        block_count: i32::try_from(blocks).unwrap_or(i32::MAX),
        explosion_particle: Some(cloud),
        explosion_sound: Some(IdOr::Id(i32::try_from(sound).unwrap_or(0))),
        // Two entries fit the field's bound.
        block_particles: vec![thrown(Particle::Poof, 0.5), thrown(Particle::Smoke, 1.0)]
            .try_into()
            .unwrap_or_default(),
    }
}
