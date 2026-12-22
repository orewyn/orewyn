//! Spreading light: the rules of vanilla's `propagateIncrease`, run level by level.
//!
//! A cell passes `level - max(1, dampening)` on to each neighbour, unless the facing shapes of
//! the two states close the gap. Vanilla runs a queue in the order that light arrives; the
//! result is the fixed point of these rules, so running the highest level first gives the same
//! levels.

use crate::light::grid::{Grid, WIDTH};
use crate::light::props::LightProps;

const ROW: isize = WIDTH.cast_signed();
const LAYER: isize = (WIDTH * WIDTH).cast_signed();

/// Index steps for down, up, north, south, west and east.
const STEPS: [isize; 6] = [-LAYER, LAYER, -ROW, ROW, -1, 1];

/// Cells at each level that have to pass light on.
pub struct Queue {
    levels: [Vec<u32>; 16],
}

impl Queue {
    /// An empty queue.
    #[must_use]
    pub fn new() -> Self {
        Self {
            levels: std::array::from_fn(|_| Vec::new()),
        }
    }

    /// Adds a cell whose level is `level`.
    pub fn push(&mut self, level: u8, cell: usize) {
        if level >= 2
            && let Ok(cell) = u32::try_from(cell)
        {
            self.levels[usize::from(level.min(15))].push(cell);
        }
    }
}

impl Default for Queue {
    fn default() -> Self {
        Self::new()
    }
}

/// Spreads the queued light through the grid and raises `light` where it arrives.
pub fn spread(props: &LightProps, grid: &Grid, light: &mut [u8], queue: &mut Queue) {
    for level in (2..=15u8).rev() {
        let cells = std::mem::take(&mut queue.levels[usize::from(level)]);
        for cell in cells {
            let from = cell as usize;
            if light[from] != level {
                continue;
            }
            let from_state = props.get(grid.classes[from]);
            for (dir, step) in STEPS.iter().enumerate() {
                let Some(to) = from.checked_add_signed(*step) else {
                    continue;
                };
                let Some(&class) = grid.classes.get(to) else {
                    continue;
                };
                let to_state = props.get(class);
                let Some(new) = level.checked_sub(to_state.cost()) else {
                    continue;
                };
                if new <= light[to] || from_state.occludes(to_state, dir) {
                    continue;
                }
                light[to] = new;
                queue.push(new, to);
            }
        }
    }
}
