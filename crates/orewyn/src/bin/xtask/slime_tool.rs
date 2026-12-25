//! `cargo xtask slime-tool`: fetch the Slime library of `AdvancedSlimePaper`, with which the
//! tests of `slime:storage` check both directions. It is GPL-3.0, so it is fetched into
//! `.cache/slime-tool/` and never committed.

use std::path::Path;

use anyhow::{Context as _, Result};

use crate::extract_data::{generator, mojang};
use crate::{flag_value, workspace_root};

/// The Java that the library is built for.
const JAVA: u32 = 25;

const INFERNAL: &str = "https://repo.infernalsuite.com/repository/maven-public";
const PAPER: &str = "https://repo.papermc.io/repository/maven-public";

/// Repository, path and SHA-1 of the library and of what it needs.
// ponytail: pinned by hand; a new release of the tool changes these lines.
const JARS: [(&str, &str, &str); 14] = [
    (
        INFERNAL,
        "com/infernalsuite/asp/core/26.3-2044679168972c1069f91a74a3cac44ac2c02e37/core-26.3-2044679168972c1069f91a74a3cac44ac2c02e37.jar",
        "637d6ff4834714c0eacc24ef54960591b4d021e5",
    ),
    (
        INFERNAL,
        "com/infernalsuite/asp/api/4.2.0-SNAPSHOT/api-4.2.0-20261129.155021-43.jar",
        "f24860cac3e4b69538149d425a6118f87650ee76",
    ),
    (
        PAPER,
        "io/papermc/paper/paper-api/26.3.build.278-stable/paper-api-26.3.build.278-stable.jar",
        "8520a8a46a5147c547b50bb0cbd3a933796623c4",
    ),
    (
        INFERNAL,
        "com/github/luben/zstd-jni/1.5.6-8/zstd-jni-1.5.6-8.jar",
        "d174b8f16193bfd60ddb22c822f754a5730ea04d",
    ),
    (
        INFERNAL,
        "net/kyori/adventure-nbt/5.1.1/adventure-nbt-5.1.1.jar",
        "b0cb57f048912d0d0fa7fa5798e0778c9a8cf231",
    ),
    (
        INFERNAL,
        "net/kyori/adventure-api/5.1.1/adventure-api-5.1.1.jar",
        "0d302403b2a732a4d986a5420b26e63ea383a66c",
    ),
    (
        INFERNAL,
        "net/kyori/adventure-key/5.1.1/adventure-key-5.1.1.jar",
        "3479950c8c7acf76db8c0d23b85aa5215306ae8c",
    ),
    (
        INFERNAL,
        "net/kyori/examination-api/1.3.0/examination-api-1.3.0.jar",
        "8a2d185275307f1e2ef2adf7152b9a0d1d44c30b",
    ),
    (
        INFERNAL,
        "net/kyori/examination-string/1.3.0/examination-string-1.3.0.jar",
        "6f34afef5c54ccce4996bc321abf77518b55b4bd",
    ),
    (
        INFERNAL,
        "it/unimi/dsi/fastutil/8.5.15/fastutil-8.5.15.jar",
        "1e885b40c9563ab0d3899b871fd0b30e958705dc",
    ),
    (
        INFERNAL,
        "com/google/guava/guava/33.3.1-jre/guava-33.3.1-jre.jar",
        "852f8b363da0111e819460021ca693cacca3e8db",
    ),
    (
        INFERNAL,
        "org/jspecify/jspecify/1.0.0/jspecify-1.0.0.jar",
        "7425a601c1c7ec76645a78d22b8c6a627edee507",
    ),
    (
        INFERNAL,
        "org/jetbrains/annotations/26.0.2/annotations-26.0.2.jar",
        "c7ce3cdeda3d18909368dfe5977332dfad326c6d",
    ),
    (
        INFERNAL,
        "org/slf4j/slf4j-api/2.0.17/slf4j-api-2.0.17.jar",
        "d9e58ac9c7779ba3bf8142aff6c830617a7fe60f",
    ),
];

/// The library of `AdvancedSlimePaper` 4.0 (Minecraft 1.21), which writes Slime version 12. It
/// runs with the other jars of the current one.
const V12_JARS: [(&str, &str, &str); 2] = [
    (
        INFERNAL,
        "com/infernalsuite/asp/core/4.0.0-336793d633d60676da14aa51e236c87d0d1fde6e/core-4.0.0-336793d633d60676da14aa51e236c87d0d1fde6e.jar",
        "c521311e1448a3130e731b0daf27e4831b164efa",
    ),
    (
        INFERNAL,
        "com/infernalsuite/asp/api/4.0.0/api-4.0.0.jar",
        "d05e8ea5434751d5522c5f3c38bb998937dbbfe2",
    ),
];

pub fn run(args: &[String]) -> Result<()> {
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    generator::check_java(&java, JAVA)?;
    let out = workspace_root().join(".cache/slime-tool");
    // Jars of an earlier pin must not stay on the class path.
    if out.exists() {
        std::fs::remove_dir_all(&out)?;
    }
    fetch(&JARS, &out)?;
    fetch(&V12_JARS, &out.join("v12"))?;
    // The tests run this Java; written last, so that a fetch that failed is not taken as done.
    std::fs::write(out.join("java"), java)?;
    eprintln!("wrote {}", out.display());
    Ok(())
}

fn fetch(jars: &[(&str, &str, &str)], dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (repository, path, sha1) in jars {
        let (_, name) = path
            .rsplit_once('/')
            .context("a jar path without a folder")?;
        mojang::download_checked(&format!("{repository}/{path}"), sha1, &dir.join(name))?;
    }
    Ok(())
}
