//! The movement checks: each move against the vanilla rules of movement
//! ([`predict`], [ADR 0460](../../../../../docs/adr/0460-predictive-movement-checks.md)),
//! and once a tick where the player is ([`checks`]). Both are plain
//! functions; this file, [`watch`] and `host` join them to the host.

pub mod checks;
mod host;
pub mod predict;
pub mod watch;

use alloc::collections::BTreeSet;

use checks::rules::Rules;
use checks::state::{POSITION_SIZE, STATE_SIZE, Sample, State};
use checks::verdict::{self, Context, Verdict};
use checks::{Flag, motion};
use orewyn::prelude::*;
use watch::{Body, Watch};

const POSITION: &str = "host:player/position";
const STATE: &str = "anticheat:core/movement";

/// What the movement checks of a tick remember is in a component; what the
/// prediction remembers starts again with the plugin.
#[derive(Default)]
pub(crate) struct Movement {
    /// Players whose client moved them in this tick. Every tick empties it.
    pub(crate) moved: BTreeSet<PlayerHandle>,
    pub(crate) watch: Watch,
}

impl Movement {
    /// Judges where each player is after the moves of the tick.
    pub(crate) fn tick(&mut self, ctx: &mut Ctx) {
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
        self.watch.tick(rules, tick);
        let positions = players.column::<[u8; POSITION_SIZE]>(POSITION);
        let states = players.column::<[u8; STATE_SIZE]>(STATE);
        let mut rows = Vec::new();
        let mut verdicts = Vec::new();
        let mut flagged = Vec::new();
        for ((player, p), s) in handles.iter().zip(positions.iter()).zip(states.iter()) {
            let mut state = State::decode(&s);
            let place = Sample::decode(&p);
            let (cx, body) = context(ctx, *player, tick, &rules);
            if let Some(f) = self.watch.observe(*player, place, body) {
                flagged.push((*player, f));
            }
            let cx = Context {
                moved: moved.contains(player),
                limit: if self.watch.judges(*player) {
                    f64::INFINITY
                } else {
                    cx.limit
                },
                ..cx
            };
            let v = verdict::judge(&mut state, place, cx, &rules);
            rows.push(state.encode());
            verdicts.push((*player, v, state.vl, cx.illegal_fly));
        }
        let _ = ctx.write("players", STATE, &rows);
        for (player, v, vl, illegal_fly) in verdicts {
            if illegal_fly && rules.setback {
                land(ctx, player);
            }
            let flags = vl.iter().copied().map(u32::from).sum();
            act(ctx, player, v, flags, &rules);
        }
        for (player, f) in flagged {
            let v = Verdict {
                setback: None, // The host did it when it refused the move.
                kick: f.kick,
                alert: f.alert,
            };
            act(ctx, player, v, f.flags.into(), &rules);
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
        predict: ctx.setting_as("predict").unwrap_or(d.predict),
        predict_allowance: ctx
            .setting_as("predict-allowance")
            .unwrap_or(d.predict_allowance),
        predict_kick_after: ctx
            .setting_as("predict-kick-after")
            .unwrap_or(d.predict_kick_after),
        alert_player: ctx.setting_as("alert-player").unwrap_or(d.alert_player),
    }
}

/// What the host says about one player: the speed limit from the
/// abilities and the round trip, whether it flies without permission, and
/// what the prediction needs.
fn context(ctx: &Ctx, player: PlayerHandle, tick: u64, rules: &Rules) -> (Context, Body) {
    let latency = ctx.latency(player).ok().flatten();
    let cap = rules.latency_cap_ms;
    let late = motion::late_ticks(latency, cap);
    match ctx.abilities(player) {
        Ok(a) => (
            Context {
                limit: motion::with_latency(
                    motion::limit(a.may_fly, a.fly_speed, rules),
                    latency,
                    cap,
                ),
                illegal_fly: motion::fly(a.flying, a.may_fly).is_some(),
                moved: true,
                tick,
            },
            Body {
                may_fly: a.may_fly,
                late,
            },
        ),
        Err(_) => (
            Context::at(motion::with_latency(rules.max_flying, latency, cap), tick),
            Body {
                may_fly: true,
                late,
            },
        ),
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

/// Carries out one verdict: alert, set back, kick. `flags` counts them.
fn act(ctx: &mut Ctx, player: PlayerHandle, v: Verdict, flags: u32, rules: &Rules) {
    if let Some(flag) = v.alert {
        let text = alert(flag, flags);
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
fn alert(flag: Flag, flags: u32) -> String {
    let what = match flag {
        Flag::Pitch(p) => format!("pitch {p:.1} is past straight up or down"),
        Flag::Speed(d) => format!("moved {d:.1} blocks in one tick"),
        Flag::Aim(g) => format!("pitch changes share no mouse step (step {g:.4})"),
        Flag::Fly => "flying without permission".into(),
        Flag::Predict(d) => format!("moved {d:.2} blocks past what a client can"),
    };
    format!(
        "Anti-cheat: {} check, {what} (flags: {flags})",
        flag.check()
    )
}
