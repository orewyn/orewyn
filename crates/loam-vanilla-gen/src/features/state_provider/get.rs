//! Reading a state from a provider.

use super::StateProvider;
use crate::features::predicate::Dir;
use crate::features::region::Region;
use crate::features::registry::State;
use crate::random::{RandomSource, WorldgenRandom};

impl StateProvider {
    /// `getOptionalState(level, random, pos)`.
    pub fn get_optional(
        &self,
        region: &mut Region,
        random: &mut WorldgenRandom,
        pos: [i32; 3],
    ) -> Option<State> {
        match self {
            Self::RuleBased(fallback, rules) => {
                for (cond, then) in rules {
                    if !cond.test(region, pos) {
                        continue;
                    }
                    if let Some(s) = then.get_optional(region, random, pos) {
                        return Some(s);
                    }
                }
                fallback
                    .as_ref()
                    .and_then(|f| f.get_optional(region, random, pos))
            }
            _ => Some(self.get(region, random, pos)),
        }
    }

    /// `getState(level, random, pos)`.
    pub fn get(&self, region: &mut Region, random: &mut WorldgenRandom, pos: [i32; 3]) -> State {
        match self {
            Self::Simple(s) => *s,
            Self::RandomBlock(states) => {
                states[random.next_int_bounded(states.len() as i32) as usize]
            }
            Self::Weighted(w) => w.pick(random).copied().unwrap_or(0),
            Self::Noise {
                noise,
                scale,
                states,
            } => {
                let s = f64::from(*scale);
                let value = noise.get(
                    f64::from(pos[0]) * s,
                    f64::from(pos[1]) * s,
                    f64::from(pos[2]) * s,
                );
                random_state(states, value)
            }
            Self::NoiseThreshold {
                noise,
                scale,
                threshold,
                high_chance,
                default,
                low,
                high,
            } => {
                let s = f64::from(*scale);
                let value = noise.get(
                    f64::from(pos[0]) * s,
                    f64::from(pos[1]) * s,
                    f64::from(pos[2]) * s,
                );
                if value < *threshold {
                    low[random.next_int_bounded(low.len() as i32) as usize]
                } else if random.next_float() < *high_chance {
                    high[random.next_int_bounded(high.len() as i32) as usize]
                } else {
                    *default
                }
            }
            Self::DualNoise { .. } => self.dual_noise(pos),
            Self::Rotated(source, direction) => {
                let dir =
                    direction.unwrap_or_else(|| Dir::ALL[random.next_int_bounded(6) as usize]);
                let mut state = source.get(region, random, pos);
                let axis = match dir {
                    Dir::West | Dir::East => "x",
                    Dir::Up | Dir::Down => "y",
                    Dir::North | Dir::South => "z",
                };
                let reg2 = &region.shared.registry;
                state = reg2.with(state, "axis", axis);
                state = reg2.with(state, "facing", dir.name());
                if !matches!(dir, Dir::Up | Dir::Down) {
                    state = reg2.with(state, "horizontal_facing", dir.name());
                }
                state
            }
            Self::RandomizedInt(source, property, values) => {
                let state = source.get(region, random, pos);
                if region.shared.registry.has_property(state, property) {
                    let v = values.sample(random);
                    region.shared.registry.with(state, property, &v.to_string())
                } else {
                    state
                }
            }
            Self::RuleBased(..) => self
                .get_optional(region, random, pos)
                .unwrap_or_else(|| region.get(pos[0], pos[1], pos[2])),
        }
    }

    /// `DualNoiseProvider.getState`.
    fn dual_noise(&self, pos: [i32; 3]) -> State {
        let Self::DualNoise {
            noise,
            scale,
            slow,
            slow_scale,
            variety,
            states,
        } = self
        else {
            return 0;
        };
        let slow_at = |p: [i32; 3]| {
            let s = f64::from(*slow_scale);
            slow.get(
                f64::from(p[0]) * s,
                f64::from(p[1]) * s,
                f64::from(p[2]) * s,
            )
        };
        let t = (f64::from(slow_at(pos)).clamp(-1.0, 1.0) + 1.0) / 2.0;
        let (lo, hi) = (f64::from(variety.0), f64::from(variety.1 + 1));
        let count = (lo + t * (hi - lo)) as i32;
        let mut possible = Vec::new();
        for i in 0..count {
            let p = [pos[0] + i * 54545, pos[1], pos[2] + i * 34234];
            possible.push(random_state(states, slow_at(p)));
        }
        let s = f64::from(*scale);
        let value = noise.get(
            f64::from(pos[0]) * s,
            f64::from(pos[1]) * s,
            f64::from(pos[2]) * s,
        );
        random_state(&possible, value)
    }
}

/// `getRandomState(states, noiseValue)`.
fn random_state(states: &[State], noise: f32) -> State {
    let placement = ((1.0 + noise) / 2.0).clamp(0.0, 0.9999);
    states[(placement * states.len() as f32) as usize]
}
