//! The match: who plays on which team, and how it starts, ends and resets.

use alloc::collections::{BTreeMap, BTreeSet};

use orewyn::satchel::blueprint::Blueprint;
use orewyn::prelude::*;

use crate::map::{self, TEAMS};
use crate::rules::{HEALTH, Purse};

/// How long a fallen player watches before returning.
const RESPAWN: u64 = 100;
/// How long the result stays before the map resets.
const CELEBRATION: u64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for two players on two teams.
    Waiting,
    /// The match starts at this tick.
    Countdown(u64),
    Playing,
    /// The match is over; the map resets at this tick.
    Over(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Life {
    Alive,
    /// Returns at this tick.
    Respawning(u64),
    /// Watches until the next match.
    Out,
}

#[derive(Debug)]
pub struct Fighter {
    pub team: usize,
    pub purse: Purse,
    pub health: u32,
    pub life: Life,
    /// Where the client says it stands, or where the plugin last put it.
    pub position: [f64; 3],
    pub rotation: [f32; 2],
}

#[derive(Debug)]
pub struct Match {
    pub world: Option<WorldHandle>,
    pub phase: Phase,
    pub fighters: BTreeMap<PlayerHandle, Fighter>,
    /// Which teams still have a bed.
    pub beds: [bool; 4],
    /// The blocks that players placed, which are the only ones they can break, beds aside.
    pub placed: BTreeSet<[i32; 3]>,
    /// The positions where the world differs from the map.
    pub changed: BTreeSet<[i32; 3]>,
    map: Option<Blueprint>,
}

impl Default for Match {
    fn default() -> Self {
        Self {
            world: None,
            phase: Phase::Waiting,
            fighters: BTreeMap::new(),
            beds: [true; 4],
            placed: BTreeSet::new(),
            changed: BTreeSet::new(),
            map: None,
        }
    }
}

/// The middle of the top of a block, where a player stands.
pub fn stand([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]
}

impl Match {
    pub fn map(&mut self) -> &Blueprint {
        self.map.get_or_insert_with(map::blueprint)
    }

    /// Puts a player somewhere and remembers that it is there.
    pub fn put(&mut self, ctx: &mut Ctx, player: PlayerHandle, at: [i32; 3]) {
        let at = stand(at);
        if let Some(f) = self.fighters.get_mut(&player) {
            f.position = at;
        }
        let _ = ctx.teleport(player, at, [0.0, 0.0]);
    }

    /// Adds a player to the smallest team. One who comes during a match watches it.
    pub fn enter(&mut self, ctx: &mut Ctx, player: PlayerHandle) {
        let size = |t: usize| self.fighters.values().filter(|f| f.team == t).count();
        let team = (0..TEAMS.len()).min_by_key(|t| size(*t)).unwrap_or(0);
        let playing = matches!(self.phase, Phase::Playing | Phase::Over(_));
        let fighter = Fighter {
            team,
            purse: Purse::default(),
            health: HEALTH,
            life: if playing { Life::Out } else { Life::Alive },
            position: stand(map::WAITING),
            rotation: [0.0, 0.0],
        };
        self.fighters.insert(player, fighter);
        let mode = if playing {
            GameMode::Spectator
        } else {
            GameMode::Adventure
        };
        let _ = ctx.set_game_mode(player, mode);
        self.put(ctx, player, map::WAITING);
        let joined = format!("You are on team {}.", TEAMS[team].name);
        let _ = ctx.tell(player, &joined);
    }

    fn sides_with(&self, keep: impl Fn(&Fighter) -> bool) -> usize {
        let teams: BTreeSet<usize> = self
            .fighters
            .values()
            .filter(|f| keep(f))
            .map(|f| f.team)
            .collect();
        teams.len()
    }

    /// Moves the match on. `countdown` is the wait before a start, in ticks.
    pub fn advance(&mut self, ctx: &mut Ctx, countdown: u64) {
        let now = ctx.tick();
        match self.phase {
            Phase::Waiting if self.sides_with(|_| true) >= 2 => {
                self.phase = Phase::Countdown(now + countdown);
                self.announce(ctx, &text!("Get ready"), &text!("The match starts soon"));
            }
            Phase::Countdown(_) if self.sides_with(|_| true) < 2 => self.phase = Phase::Waiting,
            Phase::Countdown(at) if now >= at => self.start(ctx),
            Phase::Playing => {
                self.return_fallen(ctx);
                if self.sides_with(|f| f.life != Life::Out) <= 1 {
                    self.finish(ctx);
                }
            }
            Phase::Over(at) if now >= at => self.reset(ctx),
            _ => {}
        }
    }

    pub fn announce(&self, ctx: &mut Ctx, title: &Text, subtitle: &Text) {
        for player in self.fighters.keys() {
            let _ = ctx.title(*player, title, subtitle, [5, 40, 10]);
        }
    }

    fn start(&mut self, ctx: &mut Ctx) {
        self.phase = Phase::Playing;
        let players: Vec<(PlayerHandle, usize)> =
            self.fighters.iter().map(|(p, f)| (*p, f.team)).collect();
        for (player, team) in players {
            // Survival, so that the client lets the player dig.
            let _ = ctx.set_game_mode(player, GameMode::Survival);
            self.put(ctx, player, TEAMS[team].spawn());
        }
        self.announce(ctx, &text!("Fight!"), &text!("Protect your bed"));
    }

    /// Takes a player out of the round, or starts its wait to return.
    pub fn kill(&mut self, ctx: &mut Ctx, player: PlayerHandle) {
        let now = ctx.tick();
        let Some(f) = self.fighters.get_mut(&player) else {
            return;
        };
        let back = self.beds[f.team];
        f.life = if back {
            Life::Respawning(now + RESPAWN)
        } else {
            Life::Out
        };
        f.health = HEALTH;
        let _ = ctx.set_game_mode(player, GameMode::Spectator);
        self.put(ctx, player, map::WAITING);
        let line = if back {
            text!("You return in 5 seconds")
        } else {
            text!("Your bed is gone: you are out")
        };
        let _ = ctx.title(player, &text!("You fell").color("red"), &line, [0, 40, 10]);
    }

    fn return_fallen(&mut self, ctx: &mut Ctx) {
        let now = ctx.tick();
        let mut back = Vec::new();
        for (player, f) in &mut self.fighters {
            if matches!(f.life, Life::Respawning(at) if now >= at) {
                f.life = Life::Alive;
                back.push((*player, f.team));
            }
        }
        for (player, team) in back {
            let _ = ctx.set_game_mode(player, GameMode::Survival);
            self.put(ctx, player, TEAMS[team].spawn());
        }
    }

    fn finish(&mut self, ctx: &mut Ctx) {
        let winner = self.fighters.values().find(|f| f.life != Life::Out);
        let title = winner.map_or_else(
            || text!("Nobody wins"),
            |f| text!("{} wins", TEAMS[f.team].name).color(TEAMS[f.team].color),
        );
        self.announce(ctx, &title, &text!("The map resets soon"));
        self.phase = Phase::Over(ctx.tick() + CELEBRATION);
    }

    /// Restores the map and gathers everyone for the next match.
    fn reset(&mut self, ctx: &mut Ctx) {
        self.restore(ctx);
        self.beds = [true; 4];
        self.phase = Phase::Waiting;
        let players: Vec<PlayerHandle> = self.fighters.keys().copied().collect();
        for player in players {
            if let Some(f) = self.fighters.get_mut(&player) {
                (f.purse, f.health, f.life) = (Purse::default(), HEALTH, Life::Alive);
            }
            let _ = ctx.set_game_mode(player, GameMode::Adventure);
            self.put(ctx, player, map::WAITING);
        }
    }

    fn restore(&mut self, ctx: &mut Ctx) {
        let Some(world) = self.world else {
            return;
        };
        let changed = core::mem::take(&mut self.changed);
        self.placed.clear();
        let mut blocks = Vec::with_capacity(changed.len());
        for at in changed {
            let name = crate::build::map_block(self.map(), at);
            if let Ok(state) = ctx.block_state(name) {
                blocks.push((at, state));
            }
        }
        // ponytail: one call holds 32768 blocks, far above what a round places.
        let _ = ctx.set_blocks(world, &blocks, false);
    }
}
