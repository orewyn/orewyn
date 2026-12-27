//! `cargo orewyn test`: build the packages, then run each plugin crate's own tests.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::{bindings, data, package, project, run};

const USAGE: &str = "usage: cargo orewyn test [<name> | --replay <file.orewynrpl>]";

/// Builds, then runs `cargo test` for each crate with the harness pointed at its package.
/// A name runs only the tests whose names contain it, as `cargo test <name>` does.
pub fn run(args: &[String]) -> Result<()> {
    if let Some(at) = args.iter().position(|a| a == "--replay") {
        return replay(args.get(at + 1));
    }
    let name = match args {
        [] => None,
        [name] if !name.starts_with('-') => Some(name.as_str()),
        _ => bail!("{USAGE}"),
    };
    let packages = package::run(&[])?;
    let here = std::env::current_dir()?;
    let crates = project::find(&here)?;
    for (krate, package) in crates.iter().zip(&packages) {
        let dir = package
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let mut env = vec![
            ("OREWYN_PACKAGE", package.display().to_string()),
            ("OREWYN_PACKAGE_DIR", dir),
        ];
        let sdk = krate.platform_wit.as_deref().and_then(Path::parent);
        let named = std::env::var_os(data::VARIABLE).map(PathBuf::from);
        if let Some(found) = data::folder(named, sdk, &own_checkout())? {
            env.push((data::VARIABLE, found.display().to_string()));
        }
        // A crate with its own WIT needs the same bindings for the host build of its tests.
        let (_, _, manifests) = package::read_manifests(krate)?;
        for (key, value) in bindings::environment(krate, &manifests)? {
            env.push((key, value));
        }
        let mut test = vec!["test", "-p", krate.name.as_str()];
        test.extend(name);
        run::cargo(&krate.dir, &test, &env)?;
    }
    Ok(())
}

/// The checkout of orewyn that built this binary.
fn own_checkout() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Plays a recording that a failed test saved, with the config saved next to it
/// (`<name>.orewynrpl` and `<name>.toml`), through `cargo xtask replay` of the checkout.
fn replay(file: Option<&String>) -> Result<()> {
    let file = file.context(USAGE)?;
    let here = std::env::current_dir()?;
    let platform = project::find(&here)?
        .into_iter()
        .find_map(|c| c.platform_wit)
        .context("this crate does not depend on orewyn-sdk")?;
    let root = platform.parent().context("the checkout of orewyn")?;
    let config = Path::new(file).with_extension("toml");
    run::cargo(
        root,
        &[
            "xtask",
            "replay",
            &std::path::absolute(file)?.display().to_string(),
            "--config",
            &std::path::absolute(config)?.display().to_string(),
        ],
        &[],
    )
}
