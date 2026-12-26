# sqlx-core, patched

This is sqlx-core 0.9.1 from crates.io with one change: a message from a database server that is over 5 MiB is refused before memory is reserved for it ([ADR-0647](../../docs/adr/ADR-0647-patched-sqlx-core-bounds-server-messages.md)). The change is in `src/net/socket/buffered.rs`; each part is marked `orewyn:`.

To take a new sqlx version: replace `src/`, `Cargo.toml` and the licences with those of the new `sqlx-core`, apply the marked parts again, and run `cargo nextest run -p orewyn --all-features --test it database_messages`. Without the patch these tests fail.

ponytail: a copied crate; drop it when sqlx has a limit of its own.
