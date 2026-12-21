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
use checks::{Flag, aim, motion};
use loam::prelude::*;

const POSITION: &str = "host:player/position";
const STATE: &str = "anticheat:movement/state";
/// Ticks between two alerts to one player: two seconds.
const ALERT_COOLDOWN: u64 = 40;

/// Checks pitch, speed and aim each tick. All state is in a component.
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
        let mut rows = Vec::new();
        let mut alerts = Vec::new();
        let positions = players.column::<[u8; POSITION_SIZE]>(POSITION);
        let states = players.column::<[u8; STATE_SIZE]>(STATE);
        for ((player, p), s) in players.players().zip(positions.iter()).zip(states.iter()) {
            let mut state = State::decode(&s);
            let flags = step(&mut state, Sample::decode(&p));
            let quiet = state.last_alert != 0 && tick - state.last_alert < ALERT_COOLDOWN;
            if let Some(flag) = flags.first().filter(|_| !quiet) {
                state.last_alert = tick;
                alerts.push((player, *flag, state.vl));
            }
            rows.push(state.encode());
        }
        let _ = ctx.write("players", STATE, &rows);
        for (player, flag, vl) in alerts {
            let text = alert(flag, vl);
            ctx.warn(format!("anti-cheat: {player:?}: {text}"));
            // ponytail: the flagged player reads the alert, because there are
            // no staff or kick yet. Upgrade path: alert operators (0.2.4) and
            // kick or set back (host gaps listed in the README).
            let _ = ctx.tell(player, &text);
        }
    }
}

/// Runs every check on one player's new sample and counts the flags.
fn step(state: &mut State, now: Sample) -> Vec<Flag> {
    let mut flags = Vec::new();
    flags.extend(motion::pitch(&now));
    flags.extend(motion::speed(&state.last, &now));
    flags.extend(aim::observe(state, &now));
    for flag in &flags {
        let i = match flag {
            Flag::Pitch(_) => 0,
            Flag::Speed(_) => 1,
            Flag::Aim(_) => 2,
        };
        state.vl[i] = state.vl[i].saturating_add(1);
    }
    state.last = now;
    flags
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
