//! The Veto rule: Allow, then Cancel, by band.

use orewyn_contracts::Band;

use crate::kernel::events::decision::{Entry, Outcome, Precedence, Ranked, Why, sorted};

/// A decision on a Veto field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VetoOp {
    /// Removes the Cancels of lower bands. Counts in the admin band only.
    Allow,
    /// Stops the event.
    Cancel,
}

impl Precedence for VetoOp {
    fn precedence(&self) -> u8 {
        match self {
            Self::Allow => 1,
            Self::Cancel => 2,
        }
    }
}

/// The result of a Veto field.
#[derive(Debug, Clone, PartialEq)]
pub struct VetoResult {
    /// Whether any Cancel is left.
    pub cancelled: bool,
    /// The decisions in sort order, with their outcomes.
    pub ranked: Vec<Ranked<VetoOp>>,
}

/// Merges the decisions of one Veto field.
///
/// An Allow of the admin band removes the Cancels of all lower bands. A
/// Cancel of the admin band stands against an Allow of the admin band.
#[must_use]
pub fn veto(entries: Vec<Entry<VetoOp>>) -> VetoResult {
    let entries = sorted(entries);
    let allow_band: Option<Band> = entries
        .iter()
        .filter(|e| e.op == VetoOp::Allow && e.origin.band == Band::Admin)
        .map(|e| e.origin.band)
        .min();
    let mut first_standing = true;
    let mut cancelled = false;
    let mut ranked = Vec::with_capacity(entries.len());
    for e in entries {
        let outcome = match e.op {
            VetoOp::Allow if e.origin.band == Band::Admin => Outcome::Won,
            VetoOp::Allow => Outcome::Lost(Why::NotAdmin),
            VetoOp::Cancel => {
                if allow_band.is_some_and(|a| a < e.origin.band) {
                    Outcome::Lost(Why::Allowed)
                } else {
                    cancelled = true;
                    if std::mem::take(&mut first_standing) {
                        Outcome::Won
                    } else {
                        Outcome::Agreed
                    }
                }
            }
        };
        ranked.push(Ranked {
            origin: e.origin,
            op: e.op,
            outcome,
        });
    }
    VetoResult { cancelled, ranked }
}
