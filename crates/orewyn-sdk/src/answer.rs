//! The one form of everything that a plugin asks for and gets later: the call returns a
//! [`Ticket`], and an [`Answer`] with the same ticket arrives at a handler in a later tick.

use crate::error::Error;

/// The number of one call whose answer comes later.
///
/// The handler tells which service answered, and each service has its own handler attribute.
/// In one copy, no two calls give the same number, also across services: the host counts its
/// numbers once for each plugin, and the numbers of [`Ctx::resolve`](crate::Ctx) have the
/// highest bit set. So one map from tickets can hold what waits for any service. A reload
/// can start the numbers of [`Ctx::resolve`](crate::Ctx) again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ticket(pub u64);

/// The answer to one call of this copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer<T> {
    /// The ticket that the call returned.
    pub ticket: Ticket,
    /// What was asked for, or why there is nothing.
    pub result: Result<T, Error>,
}

impl<T> Answer<T> {
    pub(crate) fn new(ticket: u64, result: Result<T, Error>) -> Self {
        Self {
            ticket: Ticket(ticket),
            result,
        }
    }
}
