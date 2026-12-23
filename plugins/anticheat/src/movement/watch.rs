//! Joins the [prediction](crate::movement::predict) to the host: who is watched, what
//! the host says about each player, and the blocks of the world.

use alloc::collections::BTreeMap;

use orewyn::prelude::*;

use crate::movement::checks::Flag;
use crate::movement::checks::rules::Rules;
use crate::movement::checks::state::Sample;
use crate::movement::checks::verdict::ALERT_COOLDOWN;
use crate::movement::host::Host;
use crate::movement::predict::Claim;
use crate::movement::predict::material::Material;
use crate::movement::predict::track::{Scene, Track};

/// How close another player has to be to push one, in blocks.
const NEAR: f64 = 1.5;

/// What the host says about a player that no block tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Body {
    /// The player may fly, so nothing is predicted.
    pub may_fly: bool,
    /// Moves that the client sends before it sees a change of the world.
    pub late: u16,
}

/// One player, from a tick system to the moves of the next tick.
#[derive(Debug)]
struct Watched {
    track: Track,
    place: Sample,
    /// Nothing is predicted: the player may fly, or the world has no physics.
    free: bool,
    /// The world has physics, as far as anybody asked.
    physics: bool,
    late: u16,
    /// A move of this tick was cancelled, so the next ones do not count.
    stopped: bool,
    /// How far past the prediction the player went, when that was too far.
    over: Option<f64>,
    flags: u16,
    last_alert: u64,
    /// The tick that observed the player last.
    seen: u64,
}

/// What to do about a player whom the prediction flagged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Flagged {
    /// The flag to tell about, unless one was told a moment ago.
    pub alert: Option<Flag>,
    /// The flag to kick for.
    pub kick: Option<Flag>,
    /// The flags so far.
    pub flags: u16,
}

/// Every player whom the plugin predicts.
#[derive(Debug, Default)]
pub struct Watch {
    players: BTreeMap<PlayerHandle, Watched>,
    materials: BTreeMap<BlockState, Material>,
    world: Option<(String, WorldHandle)>,
    rules: Rules,
    tick: u64,
}

impl Watch {
    /// Starts the tick: players whom the last one did not observe are gone.
    pub fn tick(&mut self, rules: Rules, tick: u64) {
        let last = self.tick;
        self.players.retain(|_, w| rules.predict && w.seen == last);
        self.rules = rules;
        self.tick = tick;
        self.world = None;
    }

    /// Takes over what the host says about one player at the end of a tick,
    /// and gives what the moves of the tick lead to.
    pub fn observe(&mut self, player: PlayerHandle, place: Sample, body: Body) -> Option<Flagged> {
        let rules = &self.rules;
        if !rules.predict {
            return None;
        }
        let fresh = || Watched {
            track: Track::new(place.pos, place.rot),
            place,
            free: body.may_fly,
            physics: true,
            late: body.late,
            stopped: false,
            over: None,
            flags: 0,
            last_alert: 0,
            seen: 0,
        };
        let w = self.players.entry(player).or_insert_with(fresh);
        if w.place.world != place.world {
            w.track = Track::new(place.pos, place.rot);
            w.physics = true;
        } else if w.stopped || !w.track.is_at(place.pos) {
            w.track.teleport(place.pos, place.rot);
        }
        w.place = place;
        w.seen = self.tick;
        w.free = body.may_fly || !w.physics;
        w.late = body.late;
        w.stopped = false;
        if rules.forgive_ticks > 0 && self.tick.is_multiple_of(rules.forgive_ticks) {
            w.flags = w.flags.saturating_sub(1);
        }
        let flag = Flag::Predict(w.over.take()?);
        w.flags = w.flags.saturating_add(1);
        let quiet = w.last_alert != 0 && self.tick.saturating_sub(w.last_alert) < ALERT_COOLDOWN;
        if !quiet {
            w.last_alert = self.tick;
        }
        let kick = rules.predict_kick_after > 0 && w.flags >= rules.predict_kick_after;
        Some(Flagged {
            alert: (!quiet).then_some(flag),
            kick: kick.then_some(flag),
            flags: w.flags,
        })
    }

    /// Whether each move of a player is judged. Then no distance in a tick is
    /// too far: late moves arrive together, and each of them fits.
    #[must_use]
    pub fn judges(&self, player: PlayerHandle) -> bool {
        self.players.get(&player).is_some_and(|w| !w.free)
    }

    /// Judges one move; `true` refuses it.
    pub fn refuses(&mut self, ctx: &mut Ctx, m: &PlayerMove) -> bool {
        let Some(mut w) = self.players.remove(&m.player) else {
            return false;
        };
        let refused = self.judge(ctx, m, &mut w);
        self.players.insert(m.player, w);
        refused
    }

    fn judge(&mut self, ctx: &mut Ctx, m: &PlayerMove, w: &mut Watched) -> bool {
        let motion = w.track.motion();
        let claim = Claim {
            pos: m.position.unwrap_or(motion.pos),
            rot: m.rotation.unwrap_or(motion.rot),
            wall: m.horizontal_collision,
        };
        let finite =
            claim.pos.iter().all(|v| v.is_finite()) && claim.rot.iter().all(|v| v.is_finite());
        // The host refuses what follows a cancelled move, and no number.
        if w.stopped || !finite {
            return false;
        }
        if w.free {
            w.track.follow(&claim);
            return false;
        }
        let Some(world) = self.world(ctx) else {
            return false;
        };
        let scene = Scene {
            tick: self.tick,
            late: w.late,
            allowance: self.rules.predict_allowance,
        };
        let (others, place) = (&self.players, w.place);
        let crowd = || {
            let near = |o: &&Watched| {
                o.place.world == place.world
                    && (0..3).all(|a| (o.place.pos[a] - place.pos[a]).abs() < NEAR)
            };
            u8::try_from(others.values().filter(near).count()).unwrap_or(u8::MAX)
        };
        let mut host = Host {
            ctx,
            world,
            player: m.player,
            crowd: &crowd,
            materials: &mut self.materials,
            physics: true,
        };
        let over = w.track.judge(claim, &scene, &mut host);
        let physics = host.physics;
        w.physics = physics;
        w.free = !physics;
        if over.is_none() || !physics {
            return false;
        }
        w.over = over;
        w.track.forgive();
        w.stopped = self.rules.setback;
        w.stopped
    }

    /// The world of the event, looked up once a tick.
    fn world(&mut self, ctx: &Ctx) -> Option<WorldHandle> {
        let name = ctx.event_world();
        if let Some((known, handle)) = &self.world
            && known == name
        {
            return Some(*handle);
        }
        let handle = ctx.world(name).ok()?;
        self.world = Some((name.into(), handle));
        Some(handle)
    }
}
