#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn_model::clock::{Clock as _, SystemClock};

use super::*;

/// As many names as a file holds: a search along the entries for each takes minutes
/// (#1828).
#[test]
fn a_custom_compound_of_many_keys_is_read_at_once() {
    let mut extra = NbtCompound::new();
    extra.extend((0..300_000).map(|i| (format!("mod:{i}"), Nbt::Int(i))));
    extra.insert("status", Nbt::String("minecraft:noise".into()));
    extra.insert("xPos", Nbt::Int(9));
    let custom = NbtCompound::new().with(CHUNK_EXTRA, Nbt::Compound(extra));
    let mut nbt = NbtCompound::new()
        .with("xPos", Nbt::Int(1))
        .with("status", Nbt::String("minecraft:full".into()));
    let started = SystemClock.now();
    read_custom(custom, &mut nbt);
    assert!(
        SystemClock.now().duration_since(started) < Duration::from_secs(30),
        "{started:?}"
    );
    assert_eq!(nbt.len(), 300_002);
    assert_eq!(nbt.get("xPos"), Some(&Nbt::Int(1)));
    let status = nbt.get("status").and_then(Nbt::as_str);
    assert_eq!(status, Some("minecraft:noise"));
}
