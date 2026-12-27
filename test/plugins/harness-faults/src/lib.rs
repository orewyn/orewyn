//! One plugin with every fault that the harness of `orewyn::test` must catch.
//!
//! It counts the ticks in which it sees a player, in memory, and tells each
//! player `seen N` every 5 ticks. The names of the players pick the rest:
//!
//! - `clock`: tell every tick, not every 5 ticks.
//! - `looper`: the tick handler never returns.
//! - `forgetful`: `restore` drops the count.
//! - `refuser`: `restore` fails.
//! - `slow`: `save` and `restore` each take some tens of milliseconds, as the hooks of a
//!   package with many plugins do together.
//!
//! The command `spin` never returns: one trap, too few for a pause.
//!
//! It declares `region`, which is wrong: a count in memory, no merge or split hooks.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

use alloc::vec::Vec;

use orewyn::prelude::*;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Restore {
    #[default]
    Keeps,
    Forgets,
    Fails,
    Slow,
}

/// Loop turns of each slow hook: about 40 ms, far under the deadline of one call.
const SLOW_TURNS: u32 = 100_000_000;

fn spin() {
    for turn in 0..SLOW_TURNS {
        core::hint::black_box(turn);
    }
}

#[orewyn::plugin]
struct Faults {
    seen: u32,
    every: u32,
    restore: Restore,
}

#[orewyn::handlers]
impl Faults {
    #[orewyn::tick]
    fn count(&mut self, ctx: &mut Ctx) {
        let Some(query) = ctx.query("players") else {
            return;
        };
        let players: Vec<PlayerHandle> = query.players().collect();
        if players.is_empty() {
            return;
        }
        if self.every == 0 {
            self.every = 5;
        }
        for row in query.column::<[u8; 32]>("host:player/profile").iter() {
            match orewyn::components::padded_str(row.get(16..).unwrap_or_default()) {
                "looper" => loop {
                    core::hint::black_box(&mut self.seen);
                },
                "clock" => self.every = 1,
                "forgetful" => self.restore = Restore::Forgets,
                "refuser" => self.restore = Restore::Fails,
                "slow" => self.restore = Restore::Slow,
                _ => {}
            }
        }
        self.seen += 1;
        if self.seen.is_multiple_of(self.every) {
            for player in players {
                let _ = ctx.tell(player, &text!("seen {}", self.seen).plain_text());
            }
        }
    }

    #[orewyn::command("spin")]
    fn spin(&mut self, _ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        loop {
            core::hint::black_box(&mut self.seen);
        }
    }

    #[orewyn::save]
    fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<u8>, Error> {
        if self.restore == Restore::Slow {
            spin();
        }
        let mut bytes = self.seen.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[self.every as u8, self.restore as u8]);
        Ok(bytes)
    }

    #[orewyn::restore]
    fn restore(&mut self, _ctx: &mut Ctx, _from: &str, state: Vec<u8>) -> Result<(), Error> {
        let Ok([a, b, c, d, every, restore]) = <[u8; 6]>::try_from(state.as_slice()) else {
            return Ok(());
        };
        if restore == Restore::Fails as u8 {
            return Err(Error::new("this restore always fails"));
        }
        if restore == Restore::Slow as u8 {
            spin();
        }
        self.every = u32::from(every);
        if restore != Restore::Forgets as u8 {
            self.seen = u32::from_le_bytes([a, b, c, d]);
        }
        Ok(())
    }
}
