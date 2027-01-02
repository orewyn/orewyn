//! `orewyn restore`: puts the worlds of a backup back while no instance runs.

use orewyn::config::Config;
use orewyn::instance::Parts;

#[allow(
    clippy::print_stdout,
    reason = "the report is the output of this command"
)]
pub(crate) fn run(config: &Config, name: &str, parts: &Parts) -> anyhow::Result<()> {
    let say = |line: &str| println!("{line}");
    let restored = orewyn::instance::restore_parts(config, name, parts, say)?;
    // The report comes after the log of the restore.
    orewyn::instance::logging::flush();
    for done in restored {
        println!("restored {}", done.path.display());
        if let Some(previous) = done.previous {
            println!("what was there is in {}", previous.display());
        }
    }
    Ok(())
}
