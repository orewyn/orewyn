//! Benchmark: packing a query's columns at 1, 100 and 10,000 rows.
//! Run with `cargo bench -p orewyn-kernel`. The cost must grow linearly.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a benchmark prints"
)]

use std::hint::black_box;
use std::time::Instant;

use orewyn::kernel::{Store, matching_rows, pack_column};
use orewyn::plugin::Query;

fn store(rows: usize) -> Store {
    let mut store = Store::new();
    store.define("t:profile", 32).unwrap();
    for i in 0..rows {
        let e = store.spawn();
        store.set(e, "t:profile", &[(i % 251) as u8; 32]).unwrap();
    }
    store
}

fn main() {
    let query = Query {
        read: vec!["t:profile".to_owned()],
        ..Query::default()
    };
    let mut per_row = Vec::new();
    for rows in [1usize, 100, 10_000] {
        let store = store(rows);
        let runs = (2_000_000 / rows).max(20);
        let started = Instant::now();
        for _ in 0..runs {
            let found = matching_rows(&store, &query);
            black_box(pack_column(&store, "t:profile", &found));
        }
        let ns = started.elapsed().as_nanos() as f64 / runs as f64;
        per_row.push(ns / rows as f64);
        println!(
            "pack {rows:>6} rows: {ns:>12.0} ns per query, {:>7.1} ns per row",
            ns / rows as f64
        );
    }
    println!(
        "ns per row at 10,000 rows is {:.2}x the cost at 100 rows (linear is about 1x)",
        per_row[2] / per_row[1]
    );
}
