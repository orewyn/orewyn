//! The movement checks of the Loam anti-cheat: `anticheat:movement` checks
//! each player once a tick on a game instance. The checks are in
//! [`checks`], as plain functions; this file only joins them to the host.
//! See the README for what each check catches and where its ideas come from.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod checks;

use alloc::vec::Vec;

use checks::state::{POSITION_SIZE, STATE_SIZE, Sample, State};
use checks::verdict::{self, Verdict};
use checks::{Flag, motion};
use loam::prelude::*;

const POSITION: &str = "host:player/position";
const STATE: &str = "anticheat:movement/state";

/// Checks pitch, speed and aim each tick, sets cheaters back and kicks
/// repeat offenders. All state is in a component.
#[loam::plugin(id = "anticheat:movement")]
struct Movement;

#[loam::handlers(id = "anticheat:movement")]
impl Movement {
    // The SDK gives every handler `&mut self`; this plugin keeps no memory state.
    #[allow(clippy::unused_self)]
    #[loam::tick]
    fn check(&mut self, ctx: &mut Ctx) {
        if let Some(fresh) = ctx.query("fresh") {
            let rows: Vec<[u8; STATE_SIZE]> = fresh
                .column::<[u8; POSITION_SIZE]>(POSITION)
                .iter()
                .map(|p| State::start(Sample::decode(&p)).encode())
                .collect();
            let _ = ctx.write("fresh", STATE, &rows);
        }
        let Some(players) = ctx.query("players") else {
            return;
        };
        let tick = ctx.tick();
        let handles: Vec<PlayerHandle> = players.players().collect();
        let positions = players.column::<[u8; POSITION_SIZE]>(POSITION);
        let states = players.column::<[u8; STATE_SIZE]>(STATE);
        let mut rows = Vec::new();
        let mut verdicts = Vec::new();
        for ((player, p), s) in handles.iter().zip(positions.iter()).zip(states.iter()) {
            let mut state = State::decode(&s);
            let limit = ctx.abilities(*player).map_or(motion::MAX_FLYING, |a| {
                motion::limit(a.may_fly, a.fly_speed)
            });
            let v = verdict::judge(&mut state, Sample::decode(&p), limit, tick);
            rows.push(state.encode());
            verdicts.push((*player, v, state.vl));
        }
        let _ = ctx.write("players", STATE, &rows);
        for (player, v, vl) in verdicts {
            act(ctx, player, v, vl);
        }
    }
}

/// Carries out one verdict: alert, set back, kick.
fn act(ctx: &mut Ctx, player: PlayerHandle, v: Verdict, vl: [u16; 3]) {
    if let Some(flag) = v.alert {
        let text = alert(flag, vl);
        ctx.warn(format!("anti-cheat: {player:?}: {text}"));
        // ponytail: the flagged player reads the alert, because there is no
        // list of staff yet. Upgrade path: alert operators (0.2.4).
        let _ = ctx.tell(player, &text);
    }
    if let Some(back) = v.setback {
        let _ = ctx.teleport(player, back.pos, back.rot);
    }
    if let Some(flag) = v.kick {
        ctx.warn(format!(
            "anti-cheat: kicked {player:?} for {}",
            flag.check()
        ));
        let _ = ctx.kick(
            player,
            &format!("Kicked by the anti-cheat: {} check", flag.check()),
        );
    }
}

/// The alert text for one flag.
fn alert(flag: Flag, vl: [u16; 3]) -> String {
    let what = match flag {
        Flag::Pitch(p) => format!("pitch {p:.1} is past straight up or down"),
        Flag::Speed(d) => format!("moved {d:.1} blocks in one tick"),
        Flag::Aim(g) => format!("pitch changes share no mouse step (step {g:.4})"),
    };
    let total: u32 = vl.iter().copied().map(u32::from).sum();
    format!(
        "Anti-cheat: {} check, {what} (flags: {total})",
        flag.check()
    )
}
