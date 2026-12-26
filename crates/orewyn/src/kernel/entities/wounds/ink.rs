//! A squid that a player hurts squirts ink, and a glow squid goes dark, as
//! `Squid.hurtServer` and `GlowSquid.hurtServer` of 26.4.1.
//!
//! `ponytail:` the server keeps no tilt of a squid's body, so the ink leaves against the way
//! that it swam. Upgrade path: `xBodyRot` of `Squid.aiStep`.

use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::entities::living::SQUIDS;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// The metadata index of the ticks for which a glow squid is dark.
pub(super) const DARK: u8 = 18;
const DARK_TICKS: u8 = 100;
const DROPS: u32 = 30;
const SALT: u64 = 0x0069_6e6b;

impl State {
    /// The ink of a squid that was hurt while it swam at `velocity`.
    pub(super) fn squirt(&mut self, id: EntityId, velocity: [f64; 3]) {
        let tick = self.tick;
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let squid = e.kind.info().map(|k| k.name);
        let Some(kind) = squid.filter(|name| SQUIDS.contains(name)) else {
            return;
        };
        if kind == "glow_squid" {
            // The tick tells the clients, as it counts down.
            e.wounds.dark = DARK_TICKS;
        }
        let (world, [x, y, z]) = (e.world().clone(), e.position);
        let speed = velocity.iter().map(|v| v * v).sum::<f64>().sqrt();
        let out = if speed > 1.0e-4 {
            velocity.map(|v| -v / speed)
        } else {
            [0.0, -1.0, 0.0]
        };
        let name = if kind == "squid" {
            "squid_ink"
        } else {
            "glow_squid_ink"
        };
        let mouth = [x + out[0], y + out[1] + 0.5, z + out[2]];
        let mut random = TickRandom::new(&[tick, SALT, id.0]);
        for _ in 0..DROPS {
            let mut unit = || f64::from(random.next_below(1000)) / 1000.0;
            let force = 0.3 + unit() * 2.0;
            #[expect(clippy::cast_possible_truncation, reason = "a few blocks a tick")]
            let way = out.map(|v| ((v + unit() * 0.6 - 0.3) * force) as f32);
            // With no count, the spread is the velocity of the one particle.
            self.particles_near(&world, name, mouth, (way, 0.1), 0);
        }
        let sound = format!("entity.{kind}.squirt");
        self.sound_near(&world, mouth, &sound, SoundCategory::Neutral, (0.4, 1.0));
    }
}
