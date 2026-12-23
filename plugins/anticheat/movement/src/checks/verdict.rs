//! From flags to actions: set the player back, kick, alert.
//!
//! A pitch, speed or fly flag sets the player back to the last good sample, so
//! the cheat never moves the player: the host drops the client's moves
//! until it confirms the setback. After `kick-after` such flags the
//! player is kicked. An aim flag only alerts, because the cinematic camera can
//! look like computed aim.

use alloc::vec::Vec;

use super::rules::Rules;
use super::state::{Sample, State};
use super::{Flag, aim, motion};

/// Ticks between two alerts to one player: two seconds.
pub const ALERT_COOLDOWN: u64 = 40;
/// A setback never sends a pitch outside the vanilla range.
const PITCH_RANGE: f32 = 90.0;

/// What to do about one player in one tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Verdict {
    /// Move the player back here.
    pub setback: Option<Sample>,
    /// End the connection; the reason names this check.
    pub kick: Option<Flag>,
    /// Tell about this flag.
    pub alert: Option<Flag>,
}

/// What the host says about the player this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Context {
    /// The speed limit in blocks a tick, latency included.
    pub limit: f64,
    /// The client flies without the permission to.
    pub illegal_fly: bool,
    /// The client sent a move this tick. Without one, a new position is the
    /// host's doing, such as a teleport by another plugin.
    pub moved: bool,
    /// The tick.
    pub tick: u64,
}

impl Context {
    /// A context for a player who moves and does not fly.
    #[must_use]
    pub const fn at(limit: f64, tick: u64) -> Self {
        Self {
            limit,
            illegal_fly: false,
            moved: true,
            tick,
        }
    }
}

/// Runs every check on one player's new sample, counts the flags in
/// `state` and decides.
pub fn judge(state: &mut State, now: Sample, cx: Context, rules: &Rules) -> Verdict {
    let (limit, tick) = (cx.limit, cx.tick);
    if rules.forgive_ticks > 0 && tick.is_multiple_of(rules.forgive_ticks) {
        state.vl = state.vl.map(|flags| flags.saturating_sub(1));
    }
    if !cx.moved {
        state.last = now;
    }
    let mut flags = Vec::new();
    flags.extend(cx.illegal_fly.then_some(Flag::Fly));
    flags.extend(motion::pitch(&now).filter(|_| cx.moved));
    flags.extend(motion::speed(&state.last, &now, limit));
    if rules.aim {
        flags.extend(aim::observe(state, &now));
    }
    for flag in &flags {
        let i = index(*flag);
        state.vl[i] = state.vl[i].saturating_add(1);
    }
    let moved = flags.iter().find(|f| !matches!(f, Flag::Aim(_))).copied();
    let mut verdict = Verdict::default();
    if moved.is_some() && rules.setback {
        let mut back = state.last;
        back.rot[1] = back.rot[1].clamp(-PITCH_RANGE, PITCH_RANGE);
        verdict.setback = Some(back);
        state.last = back;
    } else {
        state.last = now;
    }
    let movement_flags = state.vl[0]
        .saturating_add(state.vl[1])
        .saturating_add(state.vl[3]);
    if rules.kick_after > 0 && movement_flags >= rules.kick_after {
        verdict.kick = moved;
    }
    let quiet = state.last_alert != 0 && tick.saturating_sub(state.last_alert) < ALERT_COOLDOWN;
    if let Some(flag) = flags.first().filter(|_| !quiet) {
        state.last_alert = tick;
        verdict.alert = Some(*flag);
    }
    verdict
}

/// The place of a check in [`State::vl`].
const fn index(flag: Flag) -> usize {
    match flag {
        Flag::Pitch(_) => 0,
        Flag::Speed(_) => 1,
        Flag::Aim(_) => 2,
        // The prediction counts its own flags.
        Flag::Fly | Flag::Predict(_) => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, pitch: f32) -> Sample {
        Sample {
            world: [1; 8],
            pos: [x, 64.0, 0.0],
            rot: [0.0, pitch],
        }
    }

    #[test]
    fn a_legal_move_is_kept_and_nothing_happens() {
        let mut state = State::start(at(0.0, 0.0));
        let v = judge(
            &mut state,
            at(3.0, 10.0),
            Context::at(motion::MAX_FLYING, 100),
            &Rules::default(),
        );
        assert_eq!(v, Verdict::default());
        assert_eq!(state.last, at(3.0, 10.0));
    }

    #[test]
    fn a_teleport_is_set_back_to_the_last_good_place_and_alerted() {
        let mut state = State::start(at(0.0, 0.0));
        let v = judge(
            &mut state,
            at(1000.0, 0.0),
            Context::at(motion::MAX_FLYING, 100),
            &Rules::default(),
        );
        assert_eq!(v.setback, Some(at(0.0, 0.0)));
        assert!(matches!(v.alert, Some(Flag::Speed(_))));
        assert_eq!(v.kick, None);
        assert_eq!(state.last, at(0.0, 0.0));
    }

    #[test]
    fn a_move_by_the_host_is_kept() {
        let mut state = State::start(at(0.0, 0.0));
        let cx = Context {
            moved: false,
            ..Context::at(motion::MAX_FLYING, 100)
        };
        let v = judge(&mut state, at(1000.0, 0.0), cx, &Rules::default());
        assert_eq!(v, Verdict::default());
        assert_eq!(state.last, at(1000.0, 0.0));
    }

    #[test]
    fn a_flag_is_forgiven_each_minute() {
        let mut state = State::start(at(0.0, 0.0));
        state.vl = [0, 4, 0, 0];
        let still = |tick| Context::at(motion::MAX_FLYING, tick);
        let rules = Rules::default();
        judge(&mut state, at(0.0, 0.0), still(1199), &rules);
        assert_eq!(state.vl, [0, 4, 0, 0]);
        judge(&mut state, at(0.0, 0.0), still(1200), &rules);
        assert_eq!(state.vl, [0, 3, 0, 0]);
    }

    #[test]
    fn a_bad_pitch_is_set_back_with_a_pitch_in_range() {
        let mut state = State::start(at(0.0, 0.0));
        let v = judge(
            &mut state,
            at(0.0, 120.0),
            Context::at(motion::MAX_FLYING, 100),
            &Rules::default(),
        );
        assert_eq!(v.setback, Some(at(0.0, 0.0)));
    }

    #[test]
    fn flying_without_permission_is_set_back() {
        let mut state = State::start(at(0.0, 0.0));
        let cx = Context {
            illegal_fly: true,
            ..Context::at(motion::MAX_FLYING, 100)
        };
        let v = judge(&mut state, at(1.0, 0.0), cx, &Rules::default());
        assert_eq!(v.setback, Some(at(0.0, 0.0)));
        assert_eq!(v.alert, Some(Flag::Fly));
    }

    #[test]
    fn the_rules_can_turn_setback_and_kick_off() {
        let rules = Rules {
            setback: false,
            kick_after: 0,
            ..Rules::default()
        };
        let mut state = State::start(at(0.0, 0.0));
        for t in 0..10u32 {
            let far = at(500.0 * f64::from(t + 1), 0.0);
            let v = judge(
                &mut state,
                far,
                Context::at(motion::MAX_FLYING, 100),
                &rules,
            );
            assert_eq!((v.setback, v.kick), (None, None));
        }
    }

    #[test]
    fn the_fifth_flag_kicks_and_alerts_wait_for_the_cooldown() {
        let mut state = State::start(at(0.0, 0.0));
        let mut alerts = 0;
        let kick_at = Rules::default().kick_after;
        for t in 0..u64::from(kick_at) {
            let v = judge(
                &mut state,
                at(500.0, 0.0),
                Context::at(motion::MAX_FLYING, 100 + t),
                &Rules::default(),
            );
            alerts += usize::from(v.alert.is_some());
            assert_eq!(v.kick.is_some(), t + 1 == u64::from(kick_at), "tick {t}");
        }
        assert_eq!(alerts, 1);
    }
}
