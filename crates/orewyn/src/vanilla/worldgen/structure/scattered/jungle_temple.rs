//! `JungleTemplePiece`.

mod shell;
mod traps;

use super::super::coded::{BlockSelector, Painter};
use super::super::geom::Pos;
use super::Layout;
use crate::vanilla::worldgen::features::State;
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

/// The jungle temple.
#[derive(Debug, Default)]
pub(in super::super) struct JungleTemple;

impl Layout for JungleTemple {
    const ID: &'static str = "minecraft:tejp";
    const SIZE: Pos = [12, 10, 15];
    const PLACED: &'static [&'static str] = &[
        "placedMainChest",
        "placedHiddenChest",
        "placedTrap1",
        "placedTrap2",
    ];

    fn build(&self, p: &mut Painter<'_, '_>) {
        let mut stone = Mossy {
            cobble: p.state("cobblestone"),
            mossy: p.state("mossy_cobblestone"),
        };
        shell::build(p, &mut stone);
        traps::build(p, &mut stone);
    }
}

/// `MossStoneSelector`: cobblestone, more often mossy.
struct Mossy {
    cobble: State,
    mossy: State,
}

impl BlockSelector for Mossy {
    fn next(&mut self, random: &mut WorldgenRandom, _: Pos, _: bool) -> State {
        if random.next_float() < 0.4 {
            self.cobble
        } else {
            self.mossy
        }
    }
}
