//! `MonumentBuilding.postProcess`: the water, the shell of the building and its pillars.

mod front;
mod walls;

use super::painter::{LIGHT, Painter};

/// Places the part of the shell that lies in the chunk.
pub(super) fn place(p: &mut Painter<'_, '_>) {
    // The building starts at Y 39, and the water stands up to Y 64.
    p.water([0, 0, 0], [58, 25, 58]);
    front::wing(p, false, 0);
    front::wing(p, true, 33);
    front::entrance_archs(p);
    front::entrance_wall(p);
    front::roof(p);
    walls::lower(p);
    walls::middle(p);
    walls::upper(p);
    pillars(p);
    rim(p);
}

fn pillars(p: &mut Painter<'_, '_>) {
    for x in 0..7 {
        // The front row leaves the entrance free; only the outer columns are full.
        let rows: &[i32] = match x {
            0 | 6 => &[0, 1, 2, 3, 4, 5, 6],
            3 => &[6],
            _ => &[0, 6],
        };
        for &z in rows {
            let (bx, bz) = (x * 9, z * 9);
            for w in 0..4 {
                for d in 0..4 {
                    p.put(LIGHT, [bx + w, 0, bz + d]);
                    p.column_down(LIGHT, [bx + w, -1, bz + d]);
                }
            }
        }
    }
}

/// The water that steps outwards around the building.
fn rim(p: &mut Painter<'_, '_>) {
    for i in 0..5 {
        let y = i * 2;
        p.water([-1 - i, y, -1 - i], [-1 - i, 23, 58 + i]);
        p.water([58 + i, y, -1 - i], [58 + i, 23, 58 + i]);
        p.water([-i, y, -1 - i], [57 + i, 23, -1 - i]);
        p.water([-i, y, 58 + i], [57 + i, 23, 58 + i]);
    }
}
