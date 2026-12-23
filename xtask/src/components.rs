//! `cargo xtask components-record`: what vanilla saves and sends for each item component of
//! `crates/orewyn-edge/tests/components/cases.txt`, for the tests of the component codec.

use anyhow::{Context as _, Result};

use crate::extract_data::light::{classpath, run_java};
use crate::extract_data::mojang;
use crate::{flag_value, workspace_root};

pub fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let (id, _) = mojang::find_release(flag_value(args, "--version"))?;
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    let classpath = classpath(&root.join(".cache"), &id).context("the server's classes")?;
    let cases = root.join("crates/orewyn-edge/tests/components");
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
