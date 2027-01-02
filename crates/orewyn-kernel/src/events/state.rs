//! An event as a value that moves through typed states. A step that the
//! state graph does not allow does not compile
//! ([ADR-0037](../../../../docs/adr/ADR-0037-typestate-events.md)).
//!
//! ```text
//! Raised -> Deciding -> Resolved -> Applying -> Reacting -> Done
//!    |                         \------------------------------> Done  (cancelled)
//!    \--------------------------------------------------------> Done  (cut by the depth limit)
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};

use crate::model::{LoginDecision, StatusDecision};
use tokio::sync::oneshot;

use super::inspector::Inspector;
use super::names::{EventName, WorldName};
use super::resolve::{Decided, Defaults, Resolution};
use super::wire::Body;

/// Where the answer of an event goes, when the edge waits for it.
#[derive(Debug)]
pub enum Reply {
    /// A server list request.
    Ping(oneshot::Sender<StatusDecision>),
    /// A login.
    Login(oneshot::Sender<LoginDecision>),
    /// What the client sees of a move.
    Switch(oneshot::Sender<crate::model::Transition>),
}

/// What identifies an event and what it carries; it does not change after Raised.
#[derive(Debug)]
pub struct Core {
    /// The ID, unique in one run.
    pub id: u64,
    /// The event type.
    pub event: EventName,
    /// The world, or empty.
    pub world: WorldName,
    /// The event that applied and raised this one.
    pub parent: Option<u64>,
    /// 1 for an event with no parent.
    pub depth: u32,
    /// The parents, outermost first, as `(ID, type)`.
    pub chain: Vec<(u64, EventName)>,
    /// The input.
    pub body: Body,
    /// Where the edge waits for the answer.
    pub reply: Option<Reply>,
    /// Set when apply refused the event, with the reason.
    pub refused: Option<String>,
}

/// The decisions of an event and what they merged to.
#[derive(Debug, Default)]
pub struct Work {
    /// Every decision, in call order.
    pub decided: Vec<Decided>,
    /// The defaults of the fields.
    pub defaults: Defaults,
    /// The decisions that an apply check dropped, with the check.
    pub dropped: BTreeMap<usize, String>,
    /// The merged result.
    pub resolution: Resolution,
    /// Plugins whose fail-closed field counted as a Cancel: `(plugin, why)`.
    pub closed_by: Vec<(String, String)>,
    /// The plugins whose call failed or missed its deadline, each with a
    /// field of theirs, so nobody knows what they would have decided:
    /// `(plugin, field)`.
    pub unanswered: BTreeSet<(String, String)>,
}

/// What an event is made of.
#[derive(Debug)]
pub struct Parts {
    /// The identity and input.
    pub core: Core,
    /// The decisions and the result; empty before Resolved.
    pub work: Work,
}

/// An event in state `S`. Its parts are behind one pointer: an event moves
/// about ten times on its way to Done, and each move copies the pointer and
/// not the several hundred bytes of the parts
/// ([ADR-0163](../../../../docs/adr/ADR-0163-events-under-load.md)).
#[derive(Debug)]
pub struct Event<S> {
    parts: Box<Parts>,
    state: PhantomData<S>,
}

impl<S> Deref for Event<S> {
    type Target = Parts;

    fn deref(&self) -> &Parts {
        &self.parts
    }
}

impl<S> DerefMut for Event<S> {
    fn deref_mut(&mut self) -> &mut Parts {
        &mut self.parts
    }
}

macro_rules! states {
    ($($name:ident),*) => {$(
        #[doc = concat!("The state ", stringify!($name), ".")]
        #[derive(Debug)]
        pub struct $name;
    )*};
}
states!(Raised, Deciding, Resolved, Applying, Reacting, Done);

impl<S> Event<S> {
    fn into<T>(self, insp: &Inspector, tick: u64, name: &'static str) -> Event<T> {
        insp.state(tick, &self.core, name);
        Event {
            parts: self.parts,
            state: PhantomData,
        }
    }

    /// The identity and input, when the event is over or put off.
    #[must_use]
    pub fn into_core(self) -> Core {
        self.parts.core
    }

    /// The identity and input, and the decisions.
    #[must_use]
    pub fn into_parts(self) -> (Core, Work) {
        (self.parts.core, self.parts.work)
    }
}

impl Event<Raised> {
    /// An event that was just raised.
    pub fn raise(core: Core, insp: &Inspector, tick: u64) -> Self {
        insp.state(tick, &core, "raised");
        Self {
            parts: Box::new(Parts {
                core,
                work: Work::default(),
            }),
            state: PhantomData,
        }
    }

    /// The host cancels an event that is over `events.max-child-depth`: it
    /// never decides.
    #[must_use]
    pub fn cut(self, insp: &Inspector, tick: u64) -> Event<Done> {
        self.into(insp, tick, "done")
    }

    /// Each subscribed copy gets the batch.
    #[must_use]
    pub fn decide(self, insp: &Inspector, tick: u64) -> Event<Deciding> {
        self.into(insp, tick, "deciding")
    }
}

impl Event<Deciding> {
    /// The host merged the decisions.
    #[must_use]
    pub fn resolve(mut self, work: Work, insp: &Inspector, tick: u64) -> Event<Resolved> {
        self.work = work;
        self.into(insp, tick, "resolved")
    }
}

impl Event<Resolved> {
    /// Whether a Veto field cancelled the event.
    #[must_use]
    pub fn cancelled(&self) -> bool {
        self.work.resolution.cancelled
    }

    /// The host re-checks and applies the result.
    #[must_use]
    pub fn apply(self, insp: &Inspector, tick: u64) -> Event<Applying> {
        self.into(insp, tick, "applying")
    }

    /// A cancelled event goes straight to Done.
    #[must_use]
    pub fn cancel(self, insp: &Inspector, tick: u64) -> Event<Done> {
        self.into(insp, tick, "done")
    }
}

impl Event<Applying> {
    /// Handlers see the result.
    #[must_use]
    pub fn react(self, insp: &Inspector, tick: u64) -> Event<Reacting> {
        self.into(insp, tick, "reacting")
    }

    /// An event that apply refused is done; nobody reacts to it.
    #[must_use]
    pub fn refuse(self, insp: &Inspector, tick: u64) -> Event<Done> {
        self.into(insp, tick, "done")
    }
}

impl Event<Reacting> {
    /// The record is complete.
    #[must_use]
    pub fn done(self, insp: &Inspector, tick: u64) -> Event<Done> {
        self.into(insp, tick, "done")
    }
}
