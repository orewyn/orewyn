//! `orewyn restore`: puts the worlds of a backup back while no instance runs.

use orewyn::config::Config;

#[allow(
    clippy::print_stdout,
    reason = "the report is the output of this command"
)]
pub(crate) fn run(config: &Config, name: &str) -> anyhow::Result<()> {
    let restored = orewyn::instance::restore_backup(config, name)?;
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
