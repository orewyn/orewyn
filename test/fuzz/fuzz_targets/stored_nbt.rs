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
    // A list of up to 4 million elements of one type, whose payloads are zeros: the input
    // alone is too small to reach the budget.
    let [element @ 1..=12, a, b, c, ..] = *data else {
        return;
    };
    let len = u32::from_be_bytes([0, a % 64, b, c]);
    let mut list = vec![10, 0, 0, 9, 0, 1, b'l', element];
    list.extend_from_slice(&len.to_be_bytes());
    list.resize(list.len() + len as usize * 8 + 1, 0);
    check(&list);
});
