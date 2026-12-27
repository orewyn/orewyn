//! Drawing the land that a player carrying a map walks over, as vanilla's `MapItem.update`.

use crate::model::map::{MapData, SIDE};

const NONE: u8 = 0;
const DIRT: u8 = 10;
const STONE: u8 = 11;
const WATER: u8 = 12;
/// The shades of a colour.
const LOW: u8 = 0;
const NORMAL: u8 = 1;
const HIGH: u8 = 2;
/// The pixels of a side, as a coordinate.
const PIXELS: i32 = 128;

/// What one column of blocks shows from above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Column {
    /// The map colour of the highest block that has one.
    pub color: u8,
    /// The height of that block.
    pub height: i32,
    /// The blocks of fluid from that block down.
    pub depth: i32,
}

/// The loaded land of a world.
pub(super) trait Land {
    /// The column at `(x, z)`, `None` where no chunk is loaded.
    fn column(&self, x: i32, z: i32) -> Option<Column>;
    /// Whether the world has a ceiling, under which a map shows only noise.
    fn ceiling(&self) -> bool;
}

/// The pixels that one pass changed: `[west, north, east, south]`, all inclusive.
pub(super) type Changed = Option<[u8; 4]>;

/// The smallest rectangle that holds both.
pub(super) fn join(a: Changed, b: Changed) -> Changed {
    match (a, b) {
        (Some([x0, z0, x1, z1]), Some([a0, b0, a1, b1])) => {
            Some([x0.min(a0), z0.min(b0), x1.max(a1), z1.max(b1)])
        }
        _ => a.or(b),
    }
}

/// The colours of the blocks of one pixel, in the order they were first met.
#[derive(Debug, Default)]
struct Tally {
    colors: Vec<(u8, u32)>,
    height: f64,
    depth: i32,
}

impl Tally {
    fn add(&mut self, color: u8, times: u32) {
        match self.colors.iter_mut().find(|c| c.0 == color) {
            Some(found) => found.1 = found.1.saturating_add(times),
            None => self.colors.push((color, times)),
        }
    }

    /// The most frequent colour, the first met among equals.
    fn color(&self) -> u8 {
        let most = self.colors.iter().fold((NONE, 0), |best, &c| {
            if c.1 > best.1 { c } else { best }
        });
        most.0
    }
}

/// One pass over the map.
struct Pass<'a, L> {
    land: &'a L,
    /// Blocks of a pixel's side.
    size: i32,
    /// The north-west pixel block is this many pixels from the world's zero.
    origin: [i32; 2],
    /// The pixel that the player is on.
    at: [i32; 2],
    /// How many pixels around it are drawn.
    radius: i32,
}

impl<L: Land> Pass<'_, L> {
    /// What the blocks of the pixel `(px, pz)` hold, `None` where no chunk is loaded.
    fn tally(&self, px: i32, pz: i32) -> Option<Tally> {
        let block = |origin: i32, pixel: i32| {
            let pixel = origin.wrapping_add(pixel).wrapping_sub(64);
            pixel.wrapping_mul(self.size)
        };
        let (x, z) = (block(self.origin[0], px), block(self.origin[1], pz));
        let mut tally = Tally::default();
        let corner = self.land.column(x, z)?;
        if self.land.ceiling() {
            let mixed = x.wrapping_add(z.wrapping_mul(231_871));
            let mixed = mixed
                .wrapping_mul(mixed)
                .wrapping_mul(31_287_121)
                .wrapping_add(mixed.wrapping_mul(11));
            if (mixed >> 20) & 1 == 0 {
                tally.add(DIRT, 10);
            } else {
                tally.add(STONE, 100);
            }
            tally.height = 100.0;
            return Some(tally);
        }
        let area = self.size * self.size;
        for dx in 0..self.size {
            for dz in 0..self.size {
                let column = if dx == 0 && dz == 0 {
                    Some(corner)
                } else {
                    self.land.column(x.wrapping_add(dx), z.wrapping_add(dz))
                };
                let Some(column) = column else { continue };
                tally.depth = tally.depth.saturating_add(column.depth);
                tally.height += f64::from(column.height) / f64::from(area);
                tally.add(column.color, 1);
            }
        }
        tally.depth /= area;
        Some(tally)
    }

    /// The packed colour of a pixel: water shades by depth, land by the slope from the
    /// pixel to its north.
    fn shade(&self, tally: &Tally, north: f64, odd: i32) -> u8 {
        let color = tally.color();
        let shade = if color == WATER {
            let deep = f64::from(tally.depth) * 0.1 + f64::from(odd) * 0.2;
            match deep {
                d if d < 0.5 => HIGH,
                d if d > 0.9 => LOW,
                _ => NORMAL,
            }
        } else {
            let slope = (tally.height - north) * 4.0 / f64::from(self.size + 4)
                + (f64::from(odd) - 0.5) * 0.4;
            match slope {
                s if s > 0.6 => HIGH,
                s if s < -0.6 => LOW,
                _ => NORMAL,
            }
        };
        color * 4 + shade
    }

    /// Draws the column of pixels `px` from north to south.
    fn column(&self, map: &mut MapData, px: i32) -> Changed {
        let mut changed = None;
        let mut north = 0.0;
        let [at_x, at_z] = self.at;
        let inner = (self.radius - 2) * (self.radius - 2);
        for pz in (at_z - self.radius - 1)..(at_z + self.radius) {
            if !(0..PIXELS).contains(&px) || !(-1..PIXELS).contains(&pz) {
                continue;
            }
            let (dx, dz) = (px - at_x, pz - at_z);
            let far = dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz));
            let Some(tally) = self.tally(px, pz) else {
                continue;
            };
            let odd = (px + pz) & 1;
            let packed = self.shade(&tally, north, odd);
            north = tally.height;
            // The rim of the circle is drawn on every other pixel.
            let drawn = far < self.radius * self.radius && (far <= inner || odd != 0);
            if pz >= 0 && drawn {
                changed = join(changed, paint(map, px, pz, packed));
            }
        }
        changed
    }
}

fn paint(map: &mut MapData, px: i32, pz: i32, color: u8) -> Changed {
    let at = usize::try_from(pz).ok()? * SIDE + usize::try_from(px).ok()?;
    let pixel = map.colors.get_mut(at).filter(|p| **p != color)?;
    *pixel = color;
    let (x, z) = (u8::try_from(px).ok()?, u8::try_from(pz).ok()?);
    Some([x, z, x, z])
}

/// The `step`th pass for a player at the block `(x, z)`: every sixteenth column around it,
/// and the column after one that changed.
pub(super) fn draw<L: Land>(map: &mut MapData, land: &L, [x, z]: [i32; 2], step: u32) -> Changed {
    let size = 1_i32 << map.scale;
    let [center_x, center_z] = map.center;
    let pixel = |at: i32, middle: i32| at.saturating_sub(middle).div_euclid(size) + 64;
    let radius = PIXELS / size;
    let pass = Pass {
        land,
        size,
        origin: [center_x / size, center_z / size],
        at: [pixel(x, center_x), pixel(z, center_z)],
        radius: if land.ceiling() { radius / 2 } else { radius },
    };
    let [at_x, _] = pass.at;
    let mut changed = None;
    let mut again = false;
    for px in (at_x.saturating_sub(pass.radius) + 1)..at_x.saturating_add(pass.radius) {
        if px & 15 != i32::from((step & 15) as u8) && !again {
            continue;
        }
        let column = pass.column(map, px);
        again = column.is_some();
        changed = join(changed, column);
    }
    changed
}

#[cfg(test)]
mod tests;
