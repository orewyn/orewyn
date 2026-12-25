//! `cargo xtask components-record`: what vanilla saves and sends for each item component of
//! `crates/orewyn/tests/edge/components/cases.txt`, for the tests of the component codec.

use anyhow::{Context as _, Result};

use crate::extract_data::light::{classpath, run_java};
use crate::extract_data::mojang;
use crate::{flag_value, vanilla, workspace_root};

pub fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let (id, _) = mojang::find_release(flag_value(args, "--version"))?;
    let java = vanilla::java(args);
    let classpath = classpath(&root.join(".cache"), &id).context("the server's classes")?;
    let cases = root.join("crates/orewyn/tests/edge/components");
    run_java(
        &java,
        &classpath,
        "ComponentOracle",
        &[
            cases.join("cases.txt").as_os_str(),
            cases.join("recorded.txt").as_os_str(),
        ],
    )
}
