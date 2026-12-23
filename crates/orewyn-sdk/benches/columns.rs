//! Benchmark: the typed column slice against a hand-written loop over the raw bytes,
//! at 1, 100 and 10,000 rows. Run with `cargo bench -p orewyn-sdk --bench columns`.
//! The wrapper adds a bounds-checked chunk decode and nothing else: no copy, no allocation.

#![allow(
    clippy::disallowed_methods,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::unchecked_time_subtraction,
    reason = "a benchmark prints"
)]

use std::hint::black_box;
use std::time::Instant;

use orewyn::components::{Rows, encode_rows};

fn raw_sum(bytes: &[u8]) -> u64 {
    let mut total = 0u64;
    for chunk in bytes.as_chunks::<4>().0 {
        let mut word = [0u8; 4];
        word.copy_from_slice(chunk);
        total += u64::from(u32::from_le_bytes(word));
    }
    total
}

fn typed_sum(bytes: &[u8]) -> u64 {
    Rows::<u32>::new(bytes).iter().map(u64::from).sum()
}

fn time(label: &str, rows: usize, f: fn(&[u8]) -> u64, bytes: &[u8]) {
    let runs = (20_000_000 / rows).max(1000);
    for _ in 0..runs / 10 {
        black_box(f(black_box(bytes)));
    }
    let started = Instant::now();
    for _ in 0..runs {
        black_box(f(black_box(bytes)));
    }
    let ns = started.elapsed().as_nanos() as f64 / runs as f64;
    println!(
        "{label:<8} {rows:>6} rows: {ns:>10.0} ns per call, {:.2} ns per row",
        ns / rows as f64
    );
}

fn main() {
    for rows in [1usize, 100, 10_000] {
        let values: Vec<u32> = (0..rows as u32).collect();
        let bytes = encode_rows(&values);
        assert_eq!(raw_sum(&bytes), typed_sum(&bytes));
        time("raw", rows, raw_sum, &bytes);
        time("typed", rows, typed_sum, &bytes);
    }
}
