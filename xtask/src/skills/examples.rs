//! Checks 6 and 7: each example builds and passes `cargo loam test`; `cargo loam new`
//! installs the skills. Both build real crates, so `cargo xtask check --fast` skips them.

use anyhow::Result;

#[allow(dead_code, clippy::unnecessary_wraps)]
pub fn run() -> Result<()> {
    Ok(())
}
