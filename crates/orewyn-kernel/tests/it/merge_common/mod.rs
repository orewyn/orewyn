//! Helpers for the tests of the pure merge rules.

#![allow(dead_code, clippy::unwrap_used, reason = "shared by two test files")]

use orewyn_contracts::{Band, PluginId};
use orewyn_kernel::events::{Entry, Origin};
use proptest::prelude::*;

pub fn origin(band: u8, rank: u32, n: usize) -> Origin {
    let band = match band % 4 {
        0 => Band::Admin,
        1 => Band::Protection,
        2 => Band::Gameplay,
        _ => Band::Cosmetic,
    };
    let plugin: PluginId = format!("t:p{n}").parse().unwrap();
    Origin { band, rank, plugin }
}

pub fn entry<Op>(band: u8, rank: u32, n: usize, op: Op) -> Entry<Op> {
    Entry {
        origin: origin(band, rank, n),
        op,
    }
}

/// Entries with distinct plugins, as a test would call them.
pub fn entries<Op: Clone + std::fmt::Debug>(
    op: impl Strategy<Value = Op>,
) -> impl Strategy<Value = Vec<Entry<Op>>> {
    prop::collection::vec((0u8..4, 0u32..3, op), 0..12).prop_map(|v| {
        v.into_iter()
            .enumerate()
            .map(|(n, (b, r, op))| entry(b, r, n, op))
            .collect()
    })
}
