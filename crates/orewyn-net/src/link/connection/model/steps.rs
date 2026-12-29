//! Which step each side of the link can take, and what it does.

use super::{Action, SENT, State, WIRE, length};

fn sender(s: &State, actions: &mut Vec<Action>) {
    if s.dropped {
        return;
    }
    // A send into a queue that no writer reads fails, and the sender gives up.
    if s.written || (s.entering.is_none() && s.next == SENT.len()) {
        actions.push(Action::SenderDrops);
    } else if s.entering.is_some() {
        if s.out_queue.len() < s.queue_len {
            actions.push(Action::SenderQueues);
        }
    } else if s.out_bytes() + length(s.next) <= s.queue_bytes {
        actions.push(Action::SenderTakesBudget);
    }
}

fn writer(s: &State, actions: &mut Vec<Action>) {
    if s.written {
        return;
    }
    if s.writing.is_some() {
        if s.wire.len() < WIRE {
            actions.push(Action::WriterWrites);
        }
    } else if !s.out_queue.is_empty() {
        actions.push(Action::WriterTakes);
    } else if s.dropped {
        actions.push(Action::WriterShutsDown);
    }
}

fn reader(s: &State, actions: &mut Vec<Action>) {
    if s.ended {
        return;
    }
    let room = s.in_queue.len() < s.queue_len;
    if s.failed {
        if room {
            actions.push(Action::ReaderReports);
        }
    } else if let Some(message) = s.decoded {
        if s.in_bytes() + length(message) <= s.queue_bytes {
            actions.push(Action::ReaderTakesBudget);
        }
    } else if s.delivering.is_some() {
        if room {
            actions.push(Action::ReaderQueues);
        }
    } else if !s.wire.is_empty() {
        actions.push(Action::ReaderDecodes);
    } else if s.written {
        actions.push(Action::ReaderSeesTheEnd);
    }
}

pub(super) fn actions(s: &State, actions: &mut Vec<Action>) {
    sender(s, actions);
    writer(s, actions);
    reader(s, actions);
    if !s.failed && !s.ended {
        actions.push(Action::LinkFails);
    }
    if !s.closed && (s.ended || !s.in_queue.is_empty()) {
        actions.push(Action::ReceiverTakes);
    }
}

/// The writer and the reader end, and what they held is lost.
fn fail(s: &mut State) {
    s.failed = true;
    s.written = true;
    s.writing = None;
    s.out_queue.clear();
    s.wire.clear();
    s.decoded = None;
    s.delivering = None;
}

fn receive(s: &mut State) {
    match s.in_queue.pop_front() {
        Some(Some(message)) => s.got.push(message),
        Some(None) => s.told_of_failure = true,
        None => s.closed = true,
    }
}

pub(super) fn step(s: &mut State, action: Action) {
    match action {
        Action::SenderTakesBudget => {
            s.entering = Some(s.next);
            s.next += 1;
        }
        // A queue that is closed by now drops the message.
        Action::SenderQueues if s.written => s.entering = None,
        Action::SenderQueues => s.out_queue.extend(s.entering.take()),
        Action::SenderDrops => {
            s.dropped = true;
            s.entering = None;
        }
        Action::WriterTakes => s.writing = s.out_queue.pop_front(),
        Action::WriterWrites => s.wire.extend(s.writing.take()),
        Action::WriterShutsDown => s.written = true,
        Action::ReaderDecodes => s.decoded = s.wire.pop_front(),
        Action::ReaderTakesBudget => s.delivering = s.decoded.take(),
        Action::ReaderQueues => s.in_queue.extend(s.delivering.take().map(Some)),
        Action::ReaderSeesTheEnd => s.ended = true,
        Action::ReaderReports => {
            s.in_queue.push_back(None);
            s.ended = true;
        }
        Action::LinkFails => fail(s),
        Action::ReceiverTakes => receive(s),
    }
}
