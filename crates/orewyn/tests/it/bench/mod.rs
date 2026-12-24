//! The integration tests of `orewyn-bench`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod library;
mod trapped;
