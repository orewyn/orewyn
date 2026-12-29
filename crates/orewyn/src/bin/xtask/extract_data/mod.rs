//! `cargo xtask extract-data`: download the official vanilla server, run its
//! data generator and copy what Orewyn needs into `data/vanilla/<version>/`.
//! Nothing it writes is committed (ADR-0011).

pub(crate) mod copy;
pub(crate) mod generator;
pub(crate) mod light;
pub(crate) mod mojang;
mod network;
mod structures;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::Value;

use crate::files::copy_dir;
use crate::{flag_value, workspace_root};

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

pub fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let cache = root.join(".cache");
    fs::create_dir_all(&cache)?;

    let (id, info) = mojang::find_release(flag_value(args, "--version"))?;
    let jar = cache.join(format!("server-{id}.jar"));
    mojang::download_checked(
        &info.downloads.server.url,
        &info.downloads.server.sha1,
        &jar,
    )?;

    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    generator::check_java(&java, info.java_version.major_version)?;
    let generated = cache.join(format!("generated-{id}"));
    if generated.exists() {
        fs::remove_dir_all(&generated)?;
    }
    generator::run(&java, &jar, &generated)?;

    let out = root.join("data/vanilla").join(&id);
    if out.exists() {
        fs::remove_dir_all(&out)?;
    }
    write_output(&root, &jar, &generated, &out)?;
    fs::write(root.join("data/vanilla/NOTICE"), NOTICE)?;
    light::run(&java, &cache, &id, &out)?;
    structures::run(&cache, &id, &out)?;
    orewyn::extraction::record(&out)?;
    eprintln!("wrote {}", out.display());
    Ok(())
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
fn write_output(root: &Path, jar: &Path, generated: &Path, out: &Path) -> Result<()> {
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
    let version_json = generator::read_version_json(jar)?;
    let protocol = version_json["protocol_version"]
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .context("version.json has no protocol_version")?;
    fs::write(
        out.join("version.json"),
        serde_json::to_string_pretty(&version_json)? + "\n",
    )?;

    let synced = copy::synchronized_registries(root, protocol)?;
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
