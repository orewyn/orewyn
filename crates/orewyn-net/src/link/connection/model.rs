//! Every order in which the sender, the two tasks of a link and the receiver can take their
//! steps with small queues, and a link that fails at any moment
//! ([ADR-3259](../../../../../docs/adr/ADR-3259-a-model-checker-walks-the-concurrent-state-machines.md)).
//! It follows `pump.rs` and `LinkSender::send` step for step, with the limits as the link
//! clamps them; the queues and budgets of tokio are counts here.

mod steps;

use std::collections::VecDeque;

use stateright::{Checker as _, Model, Property};

use crate::net::link::limits::Limits;

/// The lengths of the messages that the sender sends, in order.
const SENT: [usize; 4] = [2, 1, 1, 2];

/// Frames that the connection between the two instances holds.
const WIRE: usize = 1;

/// A message, by its place in [`SENT`].
type Message = usize;

#[derive(Clone, Debug, Hash, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one fact of one party, and they change on their own"
)]
struct State {
    queue_len: usize,
    queue_bytes: usize,
    /// Messages that the sender has started to send.
    next: usize,
    /// The message that has its bytes of the budget and waits for a place in the queue.
    entering: Option<Message>,
    /// Whether the sender is dropped.
    dropped: bool,
    out_queue: VecDeque<Message>,
    writing: Option<Message>,
    /// Whether the writer task has ended.
    written: bool,
    wire: VecDeque<Message>,
    /// The message that the reader decoded and has no budget for yet.
    decoded: Option<Message>,
    /// The message that has its bytes and waits for a place in the queue.
    delivering: Option<Message>,
    /// Whether the reader task has ended.
    ended: bool,
    failed: bool,
    /// What the reader queued: a message, or `None` for the failure.
    in_queue: VecDeque<Option<Message>>,
    got: Vec<Message>,
    told_of_failure: bool,
    /// Whether the receiver saw the end of the link.
    closed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    SenderTakesBudget,
    SenderQueues,
    SenderDrops,
    WriterTakes,
    WriterWrites,
    WriterShutsDown,
    ReaderDecodes,
    ReaderTakesBudget,
    ReaderQueues,
    ReaderSeesTheEnd,
    ReaderReports,
    LinkFails,
    ReceiverTakes,
}

fn bytes<'a>(messages: impl Iterator<Item = &'a Message>) -> usize {
    messages.map(|&m| length(m)).sum()
}

/// The length of a message; none after the last.
fn length(message: Message) -> usize {
    SENT.get(message).copied().unwrap_or(0)
}

impl State {
    /// Bytes of the send budget that are taken.
    fn out_bytes(&self) -> usize {
        let held = self.entering.iter().chain(&self.out_queue);
        bytes(held.chain(&self.writing))
    }

    /// Bytes of the receive budget that are taken.
    fn in_bytes(&self) -> usize {
        bytes(self.in_queue.iter().flatten().chain(&self.delivering))
    }
}

struct Backpressure;

impl Model for Backpressure {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        let mut states = Vec::new();
        for queue_len in 1..=2 {
            for queue_bytes in 0..=4 {
                let limits = Limits {
                    max_frame: 2,
                    queue_len,
                    queue_bytes,
                    ..Limits::default()
                }
                .clamped();
                states.push(State {
                    queue_len: limits.queue_len,
                    queue_bytes: limits.queue_bytes,
                    ..State::default()
                });
            }
        }
        states
    }

    fn actions(&self, s: &State, actions: &mut Vec<Action>) {
        steps::actions(s, actions);
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        steps::step(&mut s, action);
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always("each queue keeps to its bytes", |_, s: &State| {
                s.out_bytes() <= s.queue_bytes && s.in_bytes() <= s.queue_bytes
            }),
            Property::always("messages arrive in order, none twice", |_, s: &State| {
                s.got.iter().copied().eq(0..s.got.len())
            }),
            Property::always("a clean end loses no message", |_, s: &State| {
                !s.closed || s.told_of_failure || s.got.len() == s.next
            }),
            Property::always("the receiver learns of a failure", |_, s: &State| {
                !(s.closed && s.failed) || s.told_of_failure
            }),
            Property::always("the link never gets stuck", |_, s: &State| {
                let mut actions = Vec::new();
                steps::actions(s, &mut actions);
                s.closed || actions.iter().any(|a| *a != Action::LinkFails)
            }),
            Property::sometimes("the sender waits for the budget", |_, s: &State| {
                s.next < SENT.len() && s.out_bytes() + length(s.next) > s.queue_bytes
            }),
            Property::sometimes("every message arrives", |_, s: &State| {
                s.closed && s.got.len() == SENT.len()
            }),
        ]
    }
}

#[test]
fn model_of_the_backpressure() {
    Backpressure
        .checker()
        .spawn_bfs()
        .join()
        .assert_properties();
}
