//! Every order in which two dialers and a listener with room for one link can take the steps
//! of the version handshake, for every range of the versions 1 to 3 on each side
//! ([ADR-3259](../../../../../docs/adr/ADR-3259-a-model-checker-walks-the-concurrent-state-machines.md)).
//! The bytes on the wire and the decisions of both sides are those of the link.

use stateright::{Checker as _, Model, Property};

use super::{
    Version, Versions, answer, decode_hello, decode_reply, encode_hello, encode_reply, settle,
};
use crate::net::link::error::LinkError;

/// Links that the listener holds open at once.
const ROOM: usize = 1;

/// Oldest and current version of one side.
type Range = (u16, u16);

const fn versions((oldest, current): Range) -> Versions {
    Versions {
        oldest: Version(oldest),
        current: Version(current),
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum Refusal {
    Version,
    Full,
    Other,
}

fn refusal(error: &LinkError) -> Refusal {
    match error {
        LinkError::Version { .. } => Refusal::Version,
        LinkError::Full => Refusal::Full,
        _ => Refusal::Other,
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, Default)]
enum Dialer {
    #[default]
    Idle,
    Sent(Vec<u8>),
    Answered(Vec<u8>),
    Open(u16),
    Refused(Refusal),
    Closed,
}

/// One dialer and what the listener holds for it.
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct Side {
    range: Range,
    dialer: Dialer,
    /// The version of the link that the listener holds open.
    held: Option<u16>,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct State {
    listener: Range,
    sides: Vec<Side>,
}

impl State {
    fn open(&self) -> usize {
        self.sides.iter().filter(|side| side.held.is_some()).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Dial(usize),
    ListenerAnswers(usize),
    DialerReads(usize),
    LinkEnds(usize),
}

struct Handshake;

fn listen(listener: Range, side: &mut Side, hello: &[u8], room: bool) -> Option<()> {
    let theirs = decode_hello(hello).ok()?;
    let (reply, link) = answer(versions(listener), theirs, room.then_some(()));
    side.held = link.ok().map(|(version, ())| version.0);
    side.dialer = Dialer::Answered(encode_reply(reply));
    Some(())
}

fn read(side: &mut Side, reply: &[u8]) -> Option<()> {
    let reply = decode_reply(reply).ok()?;
    side.dialer = match settle(versions(side.range), reply) {
        Ok(version) => Dialer::Open(version.0),
        Err(e) => Dialer::Refused(refusal(&e)),
    };
    Some(())
}

fn start(listener: Range, a: Range, b: Range) -> State {
    let side = |range| Side {
        range,
        dialer: Dialer::Idle,
        held: None,
    };
    State {
        listener,
        sides: vec![side(a), side(b)],
    }
}

/// Whether both ranges hold a version, worked out apart from the code of the link.
fn overlap(a: Range, b: Range) -> bool {
    a.0.max(b.0) <= a.1.min(b.1)
}

impl Model for Handshake {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let ranges: Vec<Range> = (1..=3).flat_map(|a| (a..=3).map(move |b| (a, b))).collect();
        let mut states = Vec::new();
        for &listener in &ranges {
            for &a in &ranges {
                states.extend(ranges.iter().map(|&b| start(listener, a, b)));
            }
        }
        states
    }

    fn actions(&self, s: &State, actions: &mut Vec<Action>) {
        for (i, side) in s.sides.iter().enumerate() {
            match side.dialer {
                Dialer::Idle => actions.push(Action::Dial(i)),
                Dialer::Sent(_) => actions.push(Action::ListenerAnswers(i)),
                Dialer::Answered(_) => actions.push(Action::DialerReads(i)),
                Dialer::Open(_) => actions.push(Action::LinkEnds(i)),
                Dialer::Refused(_) | Dialer::Closed => {}
            }
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        let (listener, room) = (s.listener, s.open() < ROOM);
        let (Action::Dial(i)
        | Action::ListenerAnswers(i)
        | Action::DialerReads(i)
        | Action::LinkEnds(i)) = action;
        let side = s.sides.get_mut(i)?;
        match (action, side.dialer.clone()) {
            (Action::Dial(_), _) => {
                side.dialer = Dialer::Sent(encode_hello(versions(side.range)));
            }
            (Action::ListenerAnswers(_), Dialer::Sent(hello)) => {
                listen(listener, side, &hello, room)?;
            }
            (Action::DialerReads(_), Dialer::Answered(reply)) => read(side, &reply)?,
            (Action::LinkEnds(_), _) => {
                side.dialer = Dialer::Closed;
                side.held = None;
            }
            _ => return None,
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always("both ends of a link use one version", |_, s: &State| {
                s.sides.iter().all(|side| match side.dialer {
                    Dialer::Open(v) => side.held == Some(v),
                    _ => true,
                })
            }),
            Property::always("the version is the lower current one", |_, s: &State| {
                s.sides.iter().all(|side| {
                    side.held.is_none_or(|v| {
                        v == side.range.1.min(s.listener.1) && v >= side.range.0.max(s.listener.0)
                    })
                })
            }),
            Property::always(
                "the listener holds no more links than it may",
                |_, s: &State| s.open() <= ROOM,
            ),
            Property::always(
                "only ranges without a common version clash",
                |_, s: &State| {
                    s.sides.iter().all(|side| match side.dialer {
                        Dialer::Refused(Refusal::Version) => !overlap(side.range, s.listener),
                        Dialer::Refused(Refusal::Full) | Dialer::Open(_) => {
                            overlap(side.range, s.listener)
                        }
                        Dialer::Refused(Refusal::Other) => false,
                        _ => true,
                    })
                },
            ),
            Property::sometimes("a dialer finds the listener full", |_, s: &State| {
                let full = Dialer::Refused(Refusal::Full);
                s.sides.iter().any(|side| side.dialer == full)
            }),
            Property::sometimes("a link opens after another has ended", |_, s: &State| {
                s.open() > 0 && s.sides.iter().any(|side| side.dialer == Dialer::Closed)
            }),
        ]
    }
}

#[test]
fn model_of_the_version_handshake() {
    Handshake.checker().spawn_bfs().join().assert_properties();
}
