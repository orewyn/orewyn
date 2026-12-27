//! Stored NBT, as a world or data file holds it: bad bytes are an error, never a panic, and a
//! few bytes that claim many values never decode past the memory budget.
#![no_main]

use libfuzzer_sys::fuzz_target;
use orewyn::protocol::{Nbt, NbtCompound};

/// The budget of one stored value, and the least that one value costs of it.
const BUDGET: usize = 100 * 1024 * 1024;
const LEAST_COST: usize = 9;

fn values(tag: &Nbt) -> usize {
    1 + match tag {
        Nbt::List(list) => list.items().iter().map(values).sum(),
        Nbt::Compound(c) => c.iter().map(|(_, v)| values(v)).sum(),
        _ => 0,
    }
}

fn check(bytes: &[u8]) {
    if let Ok((_, root)) = NbtCompound::decode_named(&mut &*bytes) {
        assert!(values(&Nbt::Compound(root)) <= BUDGET / LEAST_COST);
    }
}

fuzz_target!(|data: &[u8]| {
    check(data);
    // Four bytes also name a list of up to 2 million elements of one type, whose payloads are
    // zeros: the input alone is too small to reach the budget, which 2 million empty compounds
    // are over. Only four, since each such list is slow to check. A longer list of small values
    // grows past the allocation limit of `cargo xtask fuzz`, within the budget, which is an
    // estimate (ADR-0527).
    let [element @ 1..=12, a, b, c] = *data else {
        return;
    };
    let len = u32::from_be_bytes([0, a % 32, b, c]);
    let mut list = vec![10, 0, 0, 9, 0, 1, b'l', element];
    list.extend_from_slice(&len.to_be_bytes());
    list.resize(list.len() + len as usize * 8 + 1, 0);
    check(&list);
});
