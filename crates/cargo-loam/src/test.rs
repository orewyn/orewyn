//! `cargo loam test`: build the package, then run the plugin's own tests.

use anyhow::Result;

use crate::{package, run};

/// Builds, then runs `cargo test` with the harness pointed at the package.
pub fn run(args: &[String]) -> Result<()> {
    let packages = package::run(&[])?;
    let here = std::env::current_dir()?;
    let mut env = vec![(
        "LOAM_PACKAGE",
        packages
            .first()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    )];
    let mut test = vec!["test"];
    if let Some(at) = args.iter().position(|a| a == "--replay") {
        // The harness runs the recording instead of the tests.
        env.push(("LOAM_REPLAY", args.get(at + 1).cloned().unwrap_or_default()));
        test.extend(["--test", "replay"]);
    }
    run::cargo(&here, &test, &env)
}
