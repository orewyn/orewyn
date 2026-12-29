//! What a boat and the blocks around it do to each other each tick: fire, lava and cactus hurt
//! it, a bubble column throws it up or pulls it down, and it breaks lily pads.

use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Harm, block_of, hazards};

/// Ticks from when a boat meets a bubble column until it moves.
const BUBBLE_TICKS: i32 = 60;
/// The speed that a column adds downwards, or sets upwards.
const DOWN: f64 = 0.7;
const UP: f64 = 0.6;
const UP_WITH_PLAYER: f64 = 2.7;
/// What vanilla shrinks a box by before it looks for the blocks in it.
const DEFLATE: f64 = 1.0e-5;

/// The bubble column that a boat is over.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Bubble {
    /// Whether the last tick found a column under it, and whether that one pulls down.
    over: Option<bool>,
    down: bool,
    ticks: i32,
}

impl Bubble {
    pub(super) fn ticks(self) -> i32 {
        self.ticks
    }

    /// One tick of the count. Returns whether the column pulls down, when it is time to move.
    fn count(&mut self) -> Option<bool> {
        match self.over.take() {
            Some(down) => {
                self.down = down;
                if self.ticks == 0 {
                    self.ticks = BUBBLE_TICKS;
                }
            }
            None => self.ticks = 0,
        }
        if self.ticks == 0 {
            return None;
        }
        self.ticks -= 1;
        (self.ticks == 0).then_some(self.down)
    }
}

/// The lily pads that the box of a boat at `position` reaches into.
///
/// `ponytail:` where the boat is at the end of the tick, not along its path; a pad stops a
/// boat, which then still reaches into it. Upgrade path: the movement of the entity framework.
fn pads_in(chunks: &WorldChunks, [x, y, z]: [f64; 3]) -> Vec<Pos> {
    let half = WIDTH / 2.0 - DEFLATE;
    let low = block_of([x - half, y + DEFLATE, z - half]);
    let high = block_of([x + half, y + HEIGHT - DEFLATE, z + half]);
    let Some(registry) = chunks.registry() else {
        return Vec::new();
    };
    let mut pads = Vec::new();
    for bx in low[0]..=high[0] {
        for by in low[1]..=high[1] {
            for bz in low[2]..=high[2] {
                let state = chunks.state([bx, by, bz]);
                if state.and_then(|s| registry.block_name(s)) == Some("minecraft:lily_pad") {
                    pads.push([bx, by, bz]);
                }
            }
        }
    }
    pads
}

/// Whether the column that the box of a boat at `position` reaches the top of pulls down.
fn column_under(chunks: &WorldChunks, [x, y, z]: [f64; 3]) -> Option<bool> {
    let half = WIDTH / 2.0;
    let low = block_of([x - half, y, z - half]);
    let high = block_of([x + half, y + HEIGHT, z + half]);
    let registry = chunks.registry()?;
    for bx in low[0]..=high[0] {
        for by in low[1]..=high[1] {
            for bz in low[2]..=high[2] {
                let Some(state) = chunks.state([bx, by, bz]) else {
                    continue;
                };
                let open = chunks.state([bx, by + 1, bz]);
                if registry.block_name(state) == Some("minecraft:bubble_column")
                    && open.is_some_and(|above| registry.is_air(above))
                {
                    let info = registry.state(state)?;
                    return Some(info.pairs().any(|p| p == ("drag", "true")));
                }
            }
        }
    }
    None
}

impl State {
    /// Harms and moves the boat `number` of `world` by the blocks that it is in, and breaks the
    /// lily pads there into their drops. `carries` says whether a player sits in it.
    pub(super) fn feel_blocks(&mut self, world: &str, number: u64, carries: bool) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(mut boat) = chunks.boats.take(number) else {
            return;
        };
        let touched = hazards(chunks, boat.position, WIDTH, HEIGHT);
        let thrown = boat.bubble(column_under(chunks, boat.position), carries);
        let pads = pads_in(chunks, boat.position);
        chunks.boats.put(number, boat);
        if !pads.is_empty() {
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            let mut editor = Editor::new(chunks, changed);
            for pad in pads {
                editor.destroy(pad);
            }
        }
        if thrown {
            self.eject(world, number);
        }
        let amounts = [
            touched.fire,
            if touched.lava { 4.0 } else { 0.0 },
            if touched.cactus { 1.0 } else { 0.0 },
        ];
        for amount in amounts.into_iter().filter(|&a| a > 0.0) {
            self.damage_boat(world, number, Harm::hit(amount, None));
        }
    }
}

impl Boat {
    /// One tick of the bubble column under it, if any. Returns whether it pulls the boat
    /// down now, which throws the riders off.
    fn bubble(&mut self, over: Option<bool>, carries: bool) -> bool {
        let before = self.bubble.ticks;
        let moves = self.bubble.count();
        self.bubble.over = over;
        self.bubble_changed |= before != self.bubble.ticks;
        match moves {
            Some(true) => self.velocity[1] -= DOWN,
            Some(false) => self.velocity[1] = if carries { UP_WITH_PLAYER } else { UP },
            None => {}
        }
        moves == Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::Bubble;

    #[test]
    fn a_column_moves_a_boat_after_sixty_ticks() {
        let mut bubble = Bubble::default();
        let moved = (0..60).find(|_| {
            bubble.over = Some(true);
            bubble.count().is_some()
        });
        assert_eq!(moved, Some(59));
    }

    #[test]
    fn leaving_a_column_starts_it_again() {
        let mut bubble = Bubble {
            over: Some(false),
            ..Bubble::default()
        };
        assert_eq!(bubble.count(), None);
        assert_eq!(bubble.count(), None);
        assert_eq!(bubble.ticks(), 0);
    }
}
