//! The movements that give a region run its regions, one merge and one split
//! ([ADR 0091](../../../docs/adr/0091-how-the-harness-forces-regions-merges-and-splits.md)).

use crate::tools::harness::config::ScopeKind;
use crate::tools::harness::scenario::{Action, Plan};

/// Sections are 128 blocks: far enough apart that two players are two regions.
const APART: f64 = 4000.0;

fn at(i: usize, together: bool) -> Action {
    let n = f64::from(u32::try_from(i).unwrap_or(0));
    Action::MoveTo(if together { n * 8.0 } else { n * APART }, 64.0, 0.0)
}

/// Where the players start: far apart, at region scope.
pub fn placement(plan: &Plan, scope: ScopeKind) -> Vec<(String, Vec<Action>)> {
    if scope != ScopeKind::Region {
        return Vec::new();
    }
    plan.players
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), vec![at(i, false)]))
        .collect()
}

/// The moves of step `s`: together in the first third (one merge), apart in the second (one split).
pub fn moves(plan: &Plan, scope: ScopeKind, s: u64) -> Vec<(String, Action)> {
    if scope != ScopeKind::Region || plan.players.len() < 2 {
        return Vec::new();
    }
    let third = (plan.steps / 3).max(1);
    let together = if s == third {
        true
    } else if s == 2 * third {
        false
    } else {
        return Vec::new();
    };
    plan.players
        .iter()
        .enumerate()
        .map(|(i, n)| (n.clone(), at(i, together)))
        .collect()
}
