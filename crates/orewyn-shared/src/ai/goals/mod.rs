//! Goals and their selector, as `Goal`, `WrappedGoal` and `GoalSelector` of vanilla 26.4.1.

mod selector;

pub use selector::{GoalId, GoalSelector, is_full_tick};

/// What a goal takes hold of. Two goals that share a flag do not run together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flag {
    /// Walking, swimming or flying.
    Move,
    /// Where the head points.
    Look,
    /// Jumping.
    Jump,
    /// The target to attack.
    Target,
}

impl Flag {
    /// Every flag, in the order vanilla walks them.
    pub const ALL: [Self; 4] = [Self::Move, Self::Look, Self::Jump, Self::Target];

    pub(crate) const fn index(self) -> usize {
        self as usize
    }
}

/// A set of [`Flag`]s.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags(u8);

impl Flags {
    /// The set of the given flags.
    #[must_use]
    pub fn of(flags: &[Flag]) -> Self {
        Self(flags.iter().fold(0, |set, flag| set | 1 << flag.index()))
    }

    /// The set with `flag` put in or taken out.
    #[must_use]
    pub const fn with(self, flag: Flag, held: bool) -> Self {
        let bit = 1 << flag.index();
        Self(if held { self.0 | bit } else { self.0 & !bit })
    }

    /// Whether the set holds `flag`.
    #[must_use]
    pub const fn contains(self, flag: Flag) -> bool {
        self.0 & (1 << flag.index()) != 0
    }

    /// Whether the two sets share a flag.
    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// The flags of the set, in the order of [`Flag::ALL`].
    pub fn iter(self) -> impl Iterator<Item = Flag> {
        Flag::ALL
            .into_iter()
            .filter(move |flag| self.contains(*flag))
    }
}

/// One thing a mob may do. `C` is what the goal sees and changes.
pub trait Goal<C: ?Sized> {
    /// What the goal takes hold of while it runs. Read once, when the goal is added.
    fn flags(&self) -> Flags {
        Flags::default()
    }
    /// Whether the goal can start now.
    fn can_use(&mut self, context: &mut C) -> bool;
    /// Whether a running goal goes on.
    fn can_continue(&mut self, context: &mut C) -> bool {
        self.can_use(context)
    }
    /// Whether a goal of a lower priority number may take a flag from this one.
    fn is_interruptable(&self) -> bool {
        true
    }
    /// Called when the goal starts.
    fn start(&mut self, _context: &mut C) {}
    /// Called when the goal stops.
    fn stop(&mut self, _context: &mut C) {}
    /// Whether [`Goal::tick`] runs on every tick, and not only on every second one.
    fn every_tick(&self) -> bool {
        false
    }
    /// Called while the goal runs.
    fn tick(&mut self, _context: &mut C) {}
}

/// A delay in ticks as a goal that ticks every second tick counts it (`reducedTickDelay`).
#[must_use]
pub const fn reduced_tick_delay(ticks: u32) -> u32 {
    ticks.div_ceil(2)
}
