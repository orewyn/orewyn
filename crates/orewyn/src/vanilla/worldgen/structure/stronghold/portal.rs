//! `postProcess` of the portal room.

use super::door::Door;
use super::piece::Piece;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::structure::coded::Brush;

/// The twelve frames, `[x, z]` by the way they face, in the order their eyes are drawn.
const FRAMES: [(&str, [[i32; 2]; 3]); 4] = [
    ("north", [[4, 8], [5, 8], [6, 8]]),
    ("south", [[4, 12], [5, 12], [6, 12]]),
    ("east", [[3, 9], [3, 10], [3, 11]]),
    ("west", [[7, 9], [7, 10], [7, 11]]),
];

impl Piece {
    pub(super) fn portal(&self, brush: &mut Brush<'_, '_, '_>) {
        self.shell(brush, [10, 7, 15], false);
        Door::Grates.place(brush, [4, 1, 0]);
        for (min, max) in [
            ([1, 6, 1], [1, 6, 14]),
            ([9, 6, 1], [9, 6, 14]),
            ([2, 6, 1], [8, 6, 2]),
            ([2, 6, 14], [8, 6, 14]),
            ([1, 1, 1], [2, 1, 4]),
            ([8, 1, 1], [9, 1, 4]),
        ] {
            self.stone(brush, min, max, false);
        }
        let lava = brush.state("minecraft:lava", &[]);
        brush.fill(lava, [1, 1, 1], [1, 1, 3]);
        brush.fill(lava, [9, 1, 1], [9, 1, 3]);
        self.stone(brush, [3, 1, 8], [7, 1, 12], false);
        brush.fill(lava, [4, 1, 9], [6, 1, 11]);
        windows(brush);
        self.stone(brush, [4, 1, 5], [6, 1, 7], false);
        self.stone(brush, [4, 2, 6], [6, 2, 7], false);
        self.stone(brush, [4, 3, 7], [6, 3, 7], false);
        let step = brush.state("minecraft:stone_brick_stairs", &[("facing", "north")]);
        for x in 4..=6 {
            for (y, z) in [(1, 4), (2, 5), (3, 6)] {
                brush.set(step, [x, y, z]);
            }
        }
        frames(brush);
        spawner(brush);
    }
}

fn windows(brush: &mut Brush<'_, '_, '_>) {
    let along_z = brush.state(
        "minecraft:iron_bars",
        &[("north", "true"), ("south", "true")],
    );
    let along_x = brush.state("minecraft:iron_bars", &[("west", "true"), ("east", "true")]);
    for z in (3..14).step_by(2) {
        brush.fill(along_z, [0, 3, z], [0, 4, z]);
        brush.fill(along_z, [10, 3, z], [10, 4, z]);
    }
    for x in (2..9).step_by(2) {
        brush.fill(along_x, [x, 3, 15], [x, 4, 15]);
    }
}

/// The portal frames with their drawn eyes, and the portal when all of them have one.
fn frames(brush: &mut Brush<'_, '_, '_>) {
    let mut eyes = [false; 12];
    for eye in &mut eyes {
        *eye = brush.ctx.random.next_float() > 0.9;
    }
    let places = FRAMES
        .iter()
        .flat_map(|(facing, row)| row.iter().map(move |at| (*facing, *at)));
    for ((facing, [x, z]), eye) in places.zip(eyes) {
        let eye = if eye { "true" } else { "false" };
        let properties = [("facing", facing), ("eye", eye)];
        let state = brush.state("minecraft:end_portal_frame", &properties);
        brush.set(state, [x, 3, z]);
    }
    if eyes.iter().all(|e| *e) {
        let portal = brush.state("minecraft:end_portal", &[]);
        for z in 9..=11 {
            for x in 4..=6 {
                brush.set(portal, [x, 3, z]);
            }
        }
    }
}

fn spawner(brush: &mut Brush<'_, '_, '_>) {
    let pos = brush.frame.world([5, 3, 6]);
    if !brush.site.chunk_box.contains(pos) {
        return;
    }
    let state = brush.state("minecraft:spawner", &[]);
    brush.ctx.region.set(pos[0], pos[1], pos[2], state);
    brush
        .ctx
        .region
        .set_spawner_mob(pos, "minecraft:silverfish");
}
