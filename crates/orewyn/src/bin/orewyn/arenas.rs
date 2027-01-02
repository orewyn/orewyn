//! How many heaps glibc keeps.

/// The setting glibc reads at the start of a process.
const ARENAS: &str = "MALLOC_ARENA_MAX";

/// Caps the arenas of glibc at one for each core and one for the main thread, and starts the
/// binary again for glibc to read that. An operator's own setting stays. glibc allows eight
/// arenas a core, and what chunk generation frees stays in each of them. With fewer arenas than
/// busy threads, the threads wait for each other. Where the binary cannot be started again, it
/// goes on as it is.
///
/// ponytail: the number is measured on four cores; measure peak memory on sixteen or more.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) fn cap() {
    use std::os::unix::process::CommandExt as _;

    let tuned = std::env::var("GLIBC_TUNABLES").is_ok_and(|t| t.contains("glibc.malloc.arena"));
    if tuned || std::env::var_os(ARENAS).is_some() {
        return;
    }
    let Ok(program) = std::env::current_exe() else {
        return;
    };
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let mut words = std::env::args_os();
    let mut again = std::process::Command::new(program);
    if let Some(name) = words.next() {
        again.arg0(name);
    }
    // Comes back only when it failed.
    let _failed = again
        .args(words)
        .env(ARENAS, (cores + 1).to_string())
        .exec();
}

/// Only glibc has arenas to cap.
#[cfg(not(all(target_os = "linux", target_env = "gnu")))]
pub(crate) const fn cap() {}
