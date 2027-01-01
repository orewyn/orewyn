//! `cargo xtask examples`: every example plugin that the guides quote builds and passes
//! `cargo orewyn test`
//! ([ADR-2693](../../docs/adr/ADR-2693-orewyn-keeps-examples-and-no-plugin-templates.md)).

use anyhow::{Result, ensure};

use crate::{cargo_orewyn, workspace_root};

/// The folders of the examples, under `test/plugins/`.
pub const EXAMPLES: [&str; 5] = ["motd", "greeting", "engines", "worm", "wordfilter"];

pub fn run() -> Result<()> {
    let root = workspace_root();
    let work = root.join("target/examples");
    // The shared target folder stays between runs; only the copies are new.
    let _ = std::fs::remove_dir_all(&work);
    cargo_orewyn::build(&root)?;
    for example in EXAMPLES {
        eprintln!("check: example {example}: build, test");
        // A copy, so that the run leaves nothing in the source tree. It is as deep as
        // the source, so the relative path of the SDK still holds.
        let copy = work.join(example);
        cargo_orewyn::copy_crate(&root.join("test/plugins").join(example), &copy)?;
        let out = cargo_orewyn::run(&root, &copy, &["test"])?;
        ensure!(
            out.status.success(),
            "example {example} does not pass its tests:\n{}",
            cargo_orewyn::text(&out)
        );
    }
    Ok(())
}
