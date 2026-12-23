//! One player over time: how far past the prediction it went so far, what
//! late packets and changed blocks explain, and when it is enough.

use alloc::vec::Vec;

use super::body::Motion;
use super::step::Fit;
use super::{Claim, EPSILON, Space};

/// What each move that fits pays back, in blocks.
const PAID: f64 = 0.001;
/// How long after a join the client may still build the world, in moves: it
/// falls slowly, or not at all, until it has the chunks.
const SETTLE: u16 = 100;
/// The moves of one tick that are kept to be judged again.
const REPLAYED: usize = 8;
/// The host moves a player this far before the client has to load the world
/// again, in blocks.
const FAR: f64 = 8.0;
/// How far another player pushes one in a tick, and how many can.
const CROWD: f64 = 0.05;
const CROWD_MAX: u8 = 4;

/// What the world around a move is like, from the caller.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Scene {
    /// The tick.
    pub tick: u64,
    /// Moves that the client sends before it sees a change of the world.
    pub late: u16,
    /// How far past the prediction a player may go in all, in blocks.
    pub allowance: f64,
}

/// A move that did not fit, and those of the same tick after it. The next
/// tick judges them again: a block that the client placed in this tick is
/// only there then.
#[derive(Debug, Clone, PartialEq)]
struct Doubt {
    tick: u64,
    before: Motion,
    debt: f64,
    moves: Vec<Claim>,
}

/// One player.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    motion: Motion,
    /// How far past the prediction the player went, less what it paid back.
    debt: f64,
    doubt: Option<Doubt>,
    /// The last move that fitted, to see whether its blocks changed since.
    last: Option<(Motion, Claim)>,
    /// Moves for which changed blocks explain a wrong height.
    grace: u16,
    /// Moves until the client surely has the world.
    settle: u16,
    /// The next move that stays in place confirms a teleport.
    teleported: bool,
}

impl Track {
    /// A player who just came here.
    #[must_use]
    pub fn new(pos: [f64; 3], rot: [f32; 2]) -> Self {
        Self {
            motion: Motion::at(pos, rot),
            debt: 0.0,
            doubt: None,
            last: None,
            grace: 0,
            settle: SETTLE,
            teleported: true,
        }
    }

    /// Where the player is, as far as this track knows.
    #[must_use]
    pub const fn motion(&self) -> &Motion {
        &self.motion
    }

    /// Whether this track has the player at `pos`, to the bit: the client and
    /// the host repeat a position as it was sent.
    #[must_use]
    #[expect(
        clippy::float_cmp,
        reason = "a position that is repeated has the same bits"
    )]
    pub fn is_at(&self, pos: [f64; 3]) -> bool {
        self.motion.pos == pos
    }

    /// The host moved the player here: it stands still again.
    pub fn teleport(&mut self, pos: [f64; 3], rot: [f32; 2]) {
        // The client keeps what it knew about the ground until it moves.
        let may_stand = self.motion.may_stand;
        let from = self.motion.pos;
        if (0..3).any(|a| (from[a] - pos[a]).abs() > FAR) {
            self.settle = SETTLE;
        }
        self.motion = Motion {
            may_stand,
            ..Motion::at(pos, rot)
        };
        self.doubt = None;
        self.last = None;
        self.debt = 0.0;
        self.teleported = true;
    }

    /// Starts to count again, after the caller acted.
    pub fn forgive(&mut self) {
        self.debt = 0.0;
        self.doubt = None;
    }

    /// A move that nobody judges, such as a flight that the host allows.
    pub fn follow(&mut self, claim: &Claim) {
        self.motion = self.motion.follow(claim);
        self.doubt = None;
        self.last = None;
    }

    /// Judges one move. When the player went too far past the prediction it
    /// gives how far, in blocks; then the host must move the player back.
    pub fn judge(&mut self, claim: Claim, scene: &Scene, space: &mut impl Space) -> Option<f64> {
        if self.teleported {
            self.teleported = false;
            if self.is_at(claim.pos) {
                self.motion.rot = claim.rot;
                return None;
            }
        }
        self.reconsider(scene, space);
        let before = self.motion;
        let Some(fit) = before.step(&claim, space) else {
            self.follow(&claim);
            self.settle = SETTLE;
            return None;
        };
        self.motion = fit.next;
        let up = claim.pos[1] - before.pos[1];
        self.settle = if fit.next.stood || up > EPSILON {
            0
        } else {
            self.settle.saturating_sub(1)
        };
        let past = self.unexplained(&fit, up, scene, space);
        self.grace = self.grace.saturating_sub(1);
        if past <= EPSILON {
            self.debt = (self.debt - PAID).max(0.0);
            if let Some(d) = &mut self.doubt {
                d.moves.push(claim);
            } else if fit.fits() {
                self.last = Some((before, claim));
            }
            return None;
        }
        let paid = self.debt;
        self.debt += past;
        self.doubt
            .get_or_insert_with(|| Doubt {
                tick: scene.tick,
                before,
                debt: paid,
                moves: Vec::new(),
            })
            .moves
            .push(claim);
        (self.debt > scene.allowance).then_some(self.debt)
    }

    /// How far the move is past the prediction, less what is not the
    /// player's doing. `up` is how far it went up.
    fn unexplained(&mut self, fit: &Fit, up: f64, scene: &Scene, space: &mut impl Space) -> f64 {
        if fit.fits() {
            return 0.0;
        }
        let aside = if fit.aside > EPSILON {
            (fit.aside - CROWD * f64::from(space.crowd().min(CROWD_MAX))).max(0.0)
        } else {
            0.0
        };
        if fit.height <= EPSILON || up > EPSILON {
            return super::length(aside, fit.height);
        }
        if self.grace == 0 && self.blocks_changed(space) {
            // Once for each change.
            self.last = None;
            self.grace = scene.late.saturating_add(2);
        }
        if self.grace > 0 {
            // The client still stands on a block that is gone.
            self.motion.may_stand |= up >= -EPSILON;
        } else if self.settle == 0 {
            return super::length(aside, fit.height);
        }
        aside
    }

    /// Whether the last move that fitted no longer does: then the blocks of
    /// the instance changed, and the client may not have seen it yet.
    fn blocks_changed(&self, space: &mut impl Space) -> bool {
        self.last.is_some_and(|(before, claim)| {
            before.step(&claim, space).is_none_or(|again| !again.fits())
        })
    }

    /// Judges the doubtful moves of an earlier tick again, with the blocks
    /// of now.
    fn reconsider(&mut self, scene: &Scene, space: &mut impl Space) {
        let Some(doubt) = self.doubt.take_if(|d| d.tick != scene.tick) else {
            return;
        };
        if doubt.moves.len() > REPLAYED {
            return;
        }
        let mut motion = doubt.before;
        for claim in &doubt.moves {
            match motion.step(claim, space) {
                Some(fit) if fit.fits() => motion = fit.next,
                _ => return,
            }
        }
        self.motion = motion;
        self.debt = doubt.debt;
    }
}
