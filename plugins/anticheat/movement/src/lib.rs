//! The movement checks of the Loam anti-cheat: `anticheat:movement` checks
//! each player once a tick on a game instance. The checks are in
//! [`checks`], as plain functions; this file only joins them to the host.
//! See the README for what each check catches and where its ideas come from.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod checks;

use alloc::collections::BTreeSet;

use checks::rules::Rules;
use checks::state::{POSITION_SIZE, STATE_SIZE, Sample, State};
use checks::verdict::{self, Context, Verdict};
use checks::{Flag, motion};
use loam::prelude::*;

const POSITION: &str = "host:player/position";
const STATE: &str = "anticheat:movement/state";

/// Checks pitch, speed and aim each tick, sets cheaters back and kicks
/// repeat offenders. What it remembers between ticks is in a component.
#[loam::plugin(id = "anticheat:movement")]
#[derive(Default)]
struct Movement {
    /// Players whose client moved them in this tick. Every tick empties it.
    moved: BTreeSet<PlayerHandle>,
}

#[loam::handlers(id = "anticheat:movement")]
impl Movement {
    /// The host runs the reactions of a tick before its tick systems.
    #[loam::react("loam:player/move")]
    fn moved(&mut self, _: &mut Ctx, r: &Reaction<PlayerMove>) {
        self.moved.insert(r.event.player);
    }

    #[loam::tick]
    fn check(&mut self, ctx: &mut Ctx) {
        let moved = core::mem::take(&mut self.moved);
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
        let rules = rules(ctx);
        let handles: Vec<PlayerHandle> = players.players().collect();
        let positions = players.column::<[u8; POSITION_SIZE]>(POSITION);
        let states = players.column::<[u8; STATE_SIZE]>(STATE);
        let mut rows = Vec::new();
        let mut verdicts = Vec::new();
        for ((player, p), s) in handles.iter().zip(positions.iter()).zip(states.iter()) {
            let mut state = State::decode(&s);
            let cx = Context {
                moved: moved.contains(player),
                ..context(ctx, *player, tick, &rules)
            };
            let v = verdict::judge(&mut state, Sample::decode(&p), cx, &rules);
            rows.push(state.encode());
            verdicts.push((*player, v, state.vl, cx.illegal_fly));
        }
        let _ = ctx.write("players", STATE, &rows);
        for (player, v, vl, illegal_fly) in verdicts {
            if illegal_fly && rules.setback {
                land(ctx, player);
            }
            act(ctx, player, v, vl, &rules);
        }
    }
}

/// The rules from the plugin's settings; a key that is not set, or does
/// not parse, keeps its default.
fn rules(ctx: &Ctx) -> Rules {
    let d = Rules::default();
    Rules {
        max_walking: ctx.setting_as("max-walking").unwrap_or(d.max_walking),
        max_flying: ctx.setting_as("max-flying").unwrap_or(d.max_flying),
        latency_cap_ms: ctx.setting_as("latency-cap-ms").unwrap_or(d.latency_cap_ms),
        kick_after: ctx.setting_as("kick-after").unwrap_or(d.kick_after),
        forgive_ticks: ctx.setting_as("forgive-ticks").unwrap_or(d.forgive_ticks),
        setback: ctx.setting_as("setback").unwrap_or(d.setback),
        aim: ctx.setting_as("aim").unwrap_or(d.aim),
        alert_player: ctx.setting_as("alert-player").unwrap_or(d.alert_player),
    }
}

/// What the host says about one player: the speed limit from the
/// abilities and the round trip, and whether it flies without permission.
fn context(ctx: &Ctx, player: PlayerHandle, tick: u64, rules: &Rules) -> Context {
    let latency = ctx.latency(player).ok().flatten();
    let cap = rules.latency_cap_ms;
    match ctx.abilities(player) {
        Ok(a) => Context {
            limit: motion::with_latency(motion::limit(a.may_fly, a.fly_speed, rules), latency, cap),
            illegal_fly: motion::fly(a.flying, a.may_fly).is_some(),
            moved: true,
            tick,
        },
        Err(_) => Context::at(motion::with_latency(rules.max_flying, latency, cap), tick),
    }
}

/// Stops a client that flies without permission: the host sends the
/// abilities again with flying off.
fn land(ctx: &mut Ctx, player: PlayerHandle) {
    if let Ok(mut a) = ctx.abilities(player) {
        a.flying = false;
        let _ = ctx.set_abilities(player, a);
    }
}

/// Carries out one verdict: alert, set back, kick.
fn act(ctx: &mut Ctx, player: PlayerHandle, v: Verdict, vl: [u16; 4], rules: &Rules) {
    if let Some(flag) = v.alert {
        let text = alert(flag, vl);
        ctx.warn(format!("anti-cheat: {player:?}: {text}"));
        // ponytail: the flagged player reads the alert, not the staff.
        // Upgrade path: alert who has a `ctx.operator_level`.
        if rules.alert_player {
            let _ = ctx.tell(player, &text);
        }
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
fn alert(flag: Flag, vl: [u16; 4]) -> String {
    let what = match flag {
        Flag::Pitch(p) => format!("pitch {p:.1} is past straight up or down"),
        Flag::Speed(d) => format!("moved {d:.1} blocks in one tick"),
        Flag::Aim(g) => format!("pitch changes share no mouse step (step {g:.4})"),
        Flag::Fly => "flying without permission".into(),
    };
    let total: u32 = vl.iter().copied().map(u32::from).sum();
    format!(
        "Anti-cheat: {} check, {what} (flags: {total})",
        flag.check()
    )
}
