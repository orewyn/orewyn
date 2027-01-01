//! Makes `data/vanilla/<version>/`: downloads the official vanilla server, runs its
//! data generator and copies what Orewyn needs. `orewyn extract-data` and
//! `cargo xtask extract-data` both call [`extract`]. Nothing it writes is
//! committed (ADR-0011).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod copy;
mod files;
mod java;
mod light;
mod mojang;
mod network;
mod structures;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde_json::Value;

pub use files::copy_dir;
pub use java::{java_command, java_major};
pub use mojang::{Download, Downloads, JavaVersion, VersionInfo};
pub use mojang::{download_checked, find_release, previous_release};

/// Written next to the data, which is Mojang's and in no licence of Orewyn.
const NOTICE: &str = include_str!("NOTICE");

/// Reports that Orewyn uses.
const REPORTS: [&str; 5] = [
    // The commands of vanilla, which the audit compares its table with.
    "commands.json",
    "packets.json",
    "blocks.json",
    "registries.json",
    // What the management protocol of vanilla serves; its test compares with it.
    "json-rpc-api-schema.json",
];

/// What [`extract`] reads and writes.
pub struct Request<'a> {
    /// The release of the vanilla server, or `None` for the latest one.
    pub version: Option<&'a str>,
    /// The `java` program, of a JDK.
    pub java: &'a str,
    /// Where the server jar and what it unpacks are kept.
    pub cache: &'a Path,
    /// The data folder (`data-dir`), which gets a folder for the version.
    pub data: &'a Path,
    /// Told what runs, as each step of some minutes starts.
    pub progress: &'a dyn Fn(&str),
}

/// Writes the data of one release into `<data>/<version>/` and gives that folder.
///
/// # Errors
///
/// A download that fails or has the wrong SHA-1, a Java that is too old, a Java
/// program that fails, or a file that cannot be written.
pub fn extract(request: &Request<'_>) -> Result<PathBuf> {
    // The Java programs run in the cache, so no path may be relative.
    let cache = std::path::absolute(request.cache)?;
    let data = std::path::absolute(request.data)?;
    fs::create_dir_all(&cache).with_context(|| format!("creating {}", cache.display()))?;

    let (id, info) = find_release(request.version)?;
    let jar = cache.join(format!("server-{id}.jar"));
    let server = &info.downloads.server;
    (request.progress)(&format!("downloading {}", server.url));
    download_checked(&server.url, &server.sha1, &jar)?;

    let java = request.java;
    java::check(java, info.java_version.major_version)?;
    let generated = cache.join(format!("generated-{id}"));
    files::remove_dir(&generated)?;
    (request.progress)(&format!("running the data generator with {java}"));
    java::run_generator(java, &jar, &generated)?;

    let out = data.join(&id);
    files::remove_dir(&out)?;
    write_output(&jar, &generated, &out)?;
    fs::write(data.join("NOTICE"), NOTICE)?;
    light::run(java, &cache, &id, &out, request.progress)?;
    structures::run(&cache, &id, &out)?;
    orewyn_model::extraction::record(&out)?;
    Ok(out)
}

/// Worldgen registries that only the generator reads, relative to `data/minecraft`. The tags
/// of structures are named too: their registry is not synchronized, and `/locate` takes them.
const WORLDGEN_DATA: [&str; 14] = [
    "worldgen/density_function",
    "worldgen/noise",
    "worldgen/noise_settings",
    "worldgen/carver",
    "worldgen/multi_noise_biome_source_parameter_list",
    "worldgen/material_condition",
    "worldgen/material_rule",
    "worldgen/feature",
    "worldgen/placed_feature",
    "worldgen/structure",
    "worldgen/structure_set",
    "worldgen/template_pool",
    "worldgen/processor_list",
    "tags/worldgen/structure",
];

/// Data that `orewyn::vanilla::progress` reads and no client gets from a registry.
const PROGRESS_DATA: [&str; 1] = ["advancement"];
/// Data that only the loot engine reads, relative to `data/minecraft`: the loot
/// tables, the predicates they name, the number providers and the smelting recipes.
const LOOT_DATA: [&str; 5] = [
    "context_float_provider",
    "context_int_provider",
    "loot_table",
    "predicate",
    "recipe",
];

/// What trial spawners send, relative to `data/minecraft`: no client gets it, and a plugin
/// that runs them reads it through `host:vanilla-data`.
const SPAWNER_DATA: [&str; 1] = ["trial_spawner"];

/// What villagers offer, relative to `data/minecraft`. Their tags belong to a registry that
/// is not synchronized, so they are named too.
const TRADE_DATA: [&str; 3] = ["trade_set", "villager_trade", "tags/villager_trade"];

/// Copies the reports, the synchronized registries and their tags, and
/// writes `version.json` and `network.json`.
fn write_output(jar: &Path, generated: &Path, out: &Path) -> Result<()> {
    fs::create_dir_all(out.join("reports"))?;
    for report in REPORTS {
        fs::copy(
            generated.join("reports").join(report),
            out.join("reports").join(report),
        )
        .with_context(|| format!("copying report {report}"))?;
    }
    // The biome placement lists, which the game builds in code and the generator reports.
    let parameters = generated.join("reports/biome_parameters/minecraft");
    if parameters.exists() {
        copy_dir(&parameters, &out.join("reports/biome_parameters"))?;
    }
    // Each item's default components: stack sizes, durability and enchantability.
    let items = generated.join("reports/minecraft/components/item");
    if items.exists() {
        copy_dir(&items, &out.join("reports/items"))?;
    }
    let version_json = structures::version_json(jar)?;
    let protocol = version_json["protocol_version"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .context("version.json has no protocol_version")?;
    fs::write(
        out.join("version.json"),
        serde_json::to_string_pretty(&version_json)? + "\n",
    )?;

    let synced = copy::synchronized_registries(protocol)?;
    let data = generated.join("data/minecraft");
    for registry in &synced {
        let path = copy::strip_ns(registry);
        if data.join(path).exists() {
            copy_dir(&data.join(path), &out.join("data/minecraft").join(path))?;
        }
    }
    // The data that the loot engine and `orewyn::vanilla::progress` read
    // at start. The clients do not get it, so it is not in the synchronized
    // registries.
    for path in WORLDGEN_DATA
        .into_iter()
        .chain(LOOT_DATA)
        .chain(PROGRESS_DATA)
        .chain(TRADE_DATA)
        .chain(SPAWNER_DATA)
    {
        if data.join(path).exists() {
            copy_dir(&data.join(path), &out.join("data/minecraft").join(path))?;
        }
    }
    let report: BTreeMap<String, Value> =
        serde_json::from_slice(&fs::read(generated.join("reports/registries.json"))?)?;
    for registry in copy::tag_registries(&data.join("tags"))? {
        let full = format!("minecraft:{registry}");
        if report.contains_key(&full) || synced.contains(&full) {
            copy_dir(
                &data.join("tags").join(&registry),
                &out.join("data/minecraft/tags").join(&registry),
            )?;
        }
    }
    let network = network::build(out, &synced, &report)?;
    fs::write(
        out.join("network.json"),
        serde_json::to_string_pretty(&network)? + "\n",
    )?;
    Ok(())
}
