//! The integration tests of `cargo-orewyn`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod large_package;
mod new;
mod own_wit_warnings;
mod test_name;
