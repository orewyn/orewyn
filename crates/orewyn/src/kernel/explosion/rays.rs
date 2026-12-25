//! Which blocks an explosion takes, as vanilla's `ServerExplosion` finds them
//! ([ADR i0202](../../../docs/adr/i0202-explosions.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::behaviour::Pos;

/// The points of a side of the cube whose outer shell the rays go through.
const SIDE: u16 = 16;
/// The length of one step of a ray, and what each step takes from its strength.
const STEP: f64 = 0.300_000_011_920_928_96;
const FADE: f32 = 0.225_000_01;

/// The strength of TNT.
pub(crate) const TNT_RADIUS: f32 = 4.0;

/// What a ray meets at a position.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Met {
    /// Outside the world: the ray ends.
    Outside,
    /// Air: nothing to overcome.
    Air,
    /// A block or fluid with this blast resistance.
    Block(f32),
}

/// How far from its center an explosion of `radius` reaches in one tick: the longest ray,
/// or the box in which it looks for entities.
#[must_use]
pub(crate) fn reach(radius: f32) -> f64 {
    let strongest = f64::from(radius) * 1.3;
    let ray = strongest / f64::from(FADE) * STEP;
    ray.max(f64::from(radius) * 2.0 + 1.0)
}

fn unit(i: u16) -> f64 {
    f64::from(f32::from(i) / f32::from(SIDE - 1) * 2.0 - 1.0)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn block_of(at: [f64; 3]) -> Pos {
    at.map(|v| v.floor() as i32)
}

/// Every position that a ray of the explosion still has strength at, air included, each
/// once. `random` is vanilla's `nextFloat`, drawn once for each ray in vanilla's order.
// complexity: 23, from before the limit (#1446)
pub(crate) fn exploded(
    center: [f64; 3],
    radius: f32,
    mut random: impl FnMut() -> f32,
    mut met: impl FnMut(Pos) -> Met,
) -> Vec<Pos> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    let edge = |i: u16| i == 0 || i == SIDE - 1;
    for i in 0..SIDE {
        for j in 0..SIDE {
            for k in (0..SIDE).filter(|&k| edge(i) || edge(j) || edge(k)) {
                let toward = [unit(i), unit(j), unit(k)];
                let length = toward.iter().map(|v| v * v).sum::<f64>().sqrt();
                let step = toward.map(|v| v / length * STEP);
                let mut at = center;
                let mut strength = radius * (0.7 + random() * 0.6);
                while strength > 0.0 {
                    let pos = block_of(at);
                    match met(pos) {
                        Met::Outside => break,
                        Met::Air => {}
                        Met::Block(resistance) => strength -= (resistance + 0.3) * 0.3,
                    }
                    if strength > 0.0 && seen.insert(pos) {
                        out.push(pos);
                    }
                    at = std::array::from_fn(|a| at[a] + step[a]);
                    strength -= FADE;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One tick of TNT stays within the merge buffer of a region (ADR 0065), one section,
    /// so it reaches no block or entity of another region.
    #[test]
    fn tnt_reaches_no_further_than_the_merge_buffer() {
        assert!(reach(TNT_RADIUS) <= 16.0);
    }
}
