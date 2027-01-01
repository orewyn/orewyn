//! What the proxy does with a frame that it carries.

use crate::edge::error::EdgeError;
use crate::edge::io::payload;
use crate::protocol::Packet;

/// What becomes of a frame that one side sent.
pub(super) enum Pass {
    /// The other side gets it.
    On,
    /// It goes no further.
    Stop,
    /// The other side gets this one in its place.
    Instead(Vec<u8>),
    /// The proxy could not build what it sends for it.
    Fail(EdgeError),
}

impl Pass {
    pub(super) const fn when(on: bool) -> Self {
        if on { Self::On } else { Self::Stop }
    }

    /// Keeps back a frame that the proxy has an `answer` to, whose packets go into
    /// `answers`.
    pub(super) fn answered<P: Packet>(
        answer: Option<Result<impl IntoIterator<Item = P>, EdgeError>>,
        answers: &mut Vec<Vec<u8>>,
    ) -> Self {
        match answer {
            Some(Ok(answer)) => {
                answers.extend(answer.into_iter().map(|p| payload(&p)));
                Self::Stop
            }
            Some(Err(e)) => Self::Fail(e),
            None => Self::On,
        }
    }
}
