//! What players place and break.

use orewyn::satchel::blueprint::Blueprint;
use orewyn::satchel::geom::BlockPos;
use orewyn::prelude::*;

use crate::game::{Life, Match, Phase};
use crate::map::{self, TEAMS};

/// The block of the map at a position.
pub fn map_block(map: &Blueprint, [x, y, z]: [i32; 3]) -> &'static str {
    map.block_at(BlockPos::new(x, y, z))
        .unwrap_or("minecraft:air")
}

const fn beside([x, y, z]: [i32; 3], face: BlockFace) -> [i32; 3] {
    match face {
        BlockFace::Down => [x, y - 1, z],
        BlockFace::Up => [x, y + 1, z],
        BlockFace::North => [x, y, z - 1],
        BlockFace::South => [x, y, z + 1],
        BlockFace::West => [x - 1, y, z],
        BlockFace::East => [x + 1, y, z],
    }
}

/// Whether blocks may be placed here: inside the arena, and not on a spawn, forge or bed.
fn open_ground([x, y, z]: [i32; 3]) -> bool {
    let inside = x.abs() <= map::LIMIT && z.abs() <= map::LIMIT && y <= map::CEILING && y > 40;
    let taken = TEAMS.iter().any(|t| {
        let [sx, sy, sz] = t.spawn();
        let on_spawn = x == sx && z == sz && (sy..=sy + 1).contains(&y);
        on_spawn || t.bed().contains(&[x, y, z])
    });
    inside && !taken
}

impl Match {
    /// The team whose standing bed has a block here.
    fn bed_at(&self, at: [i32; 3]) -> Option<usize> {
        (0..TEAMS.len()).find(|t| self.beds[*t] && TEAMS[*t].bed().contains(&at))
    }

    /// A player may break what players placed, and the beds of other teams.
    pub fn may_break(&self, player: PlayerHandle, at: [i32; 3]) -> bool {
        let Some(f) = self.fighters.get(&player) else {
            return false;
        };
        self.phase == Phase::Playing
            && f.life == Life::Alive
            && (self.placed.contains(&at) || self.bed_at(at).is_some_and(|t| t != f.team))
    }

    /// The instance broke a block that [`Match::may_break`] allowed.
    pub fn broke(&mut self, ctx: &mut Ctx, at: [i32; 3]) {
        if self.placed.remove(&at) {
            return;
        }
        let Some(team) = self.bed_at(at) else {
            return;
        };
        self.beds[team] = false;
        let [foot, head] = TEAMS[team].bed();
        self.changed.extend([foot, head]);
        // The instance takes one half; the other goes too.
        if let (Some(world), Ok(air)) = (self.world, ctx.block_state("minecraft:air")) {
            let _ = ctx.set_blocks(world, &[(foot, air), (head, air)], false);
        }
        let title = text!("{}'s bed is gone", TEAMS[team].name).color(TEAMS[team].color);
        self.announce(ctx, &title, &text!("They cannot return"));
    }

    /// A right click on a block places team wool against the face.
    pub fn place(&mut self, ctx: &mut Ctx, player: PlayerHandle, on: [i32; 3], face: BlockFace) {
        let at = beside(on, face);
        let Some(world) = self.world else {
            return;
        };
        // Air of the map, or where a bed was broken.
        let free = !self.placed.contains(&at)
            && (self.changed.contains(&at) || map_block(self.map(), at) == "minecraft:air");
        let Some(f) = self.fighters.get_mut(&player) else {
            return;
        };
        let allowed = self.phase == Phase::Playing && f.life == Life::Alive && f.purse.wool > 0;
        if !allowed || !free || !open_ground(at) {
            return;
        }
        let Ok(wool) = ctx.block_state(TEAMS[f.team].wool) else {
            return;
        };
        if ctx.set_blocks(world, &[(at, wool)], false).is_ok() {
            f.purse.wool -= 1;
            self.placed.insert(at);
            self.changed.insert(at);
        }
    }
}
