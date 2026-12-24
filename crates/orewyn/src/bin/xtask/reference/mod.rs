//! `cargo xtask reference-chunks`: record reference chunks from the vanilla
//! server into `data/vanilla/<version>/reference/<set>/<seed>/`, or for the Nether
//! (`--dimension nether`) `reference/the_nether/<set>/<seed>/`.
//!
//! For each set and seed it runs the vanilla server twice on a fresh world,
//! with `generate-structures=false` (`true` for the `structures` set): once loading the chunks in order, once in
//! the reverse order. The first run is kept as a world folder. Chunks that
//! differ between the runs depend on vanilla's load order, and the manifest
//! lists them. A Java agent writes the order in which the first run decorated its chunks into
//! `order.txt`, which the features parity check replays (`order.rs`). `--preset` records an
//! overworld of another world preset (`preset.rs`). Nothing it writes is committed (ADR 0012). `--entities` records
//! entity and POI files instead (`entities.rs`).

mod animals;
mod dimension;
mod entities;
mod entity_commands;
mod landmarks;
mod order;
pub mod pack;
mod plan;
mod preset;
mod record;
mod relight;
mod run;
pub(crate) mod server;
mod verify;

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::{flag_value, workspace_root};
use dimension::Dimension;
use run::{Config, Set};

pub fn run(args: &[String]) -> Result<()> {
    if !args.iter().any(|a| a == "--accept-eula") {
        bail!(
            "the vanilla server needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
             pass --accept-eula to accept it"
        );
    }
    let root = workspace_root();
    let version = flag_value(args, "--version")
        .map_or_else(|| target_version(&root), |v| Ok(v.to_owned()))?;
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    let jar = root.join(".cache").join(format!("server-{version}.jar"));
    if !jar.exists() {
        bail!(
            "{} not found: run `cargo xtask extract-data` first",
            jar.display()
        );
    }
    let vanilla = root.join("data/vanilla").join(&version);
    let dimension = Dimension::parse(flag_value(args, "--dimension"))?;
    if args.iter().any(|a| a == "--entities") {
        let scratch = root
            .join(".cache")
            .join(format!("reference-{version}-entities"));
        entities::run(&java, &jar, &scratch, &vanilla.join("reference-entities"))?;
        return animals::run(&java, &jar, &scratch, &vanilla.join("reference-animals"));
    }
    if let Some(world) = flag_value(args, "--verify") {
        let scratch = root
            .join(".cache")
            .join(format!("reference-{version}-verify"));
        let world = Path::new(world);
        return verify::run(&java, &jar, &scratch, world, dimension);
    }
    let preset = preset::parse(flag_value(args, "--preset"))?;
    let set = flag_value(args, "--set");
    if set == Some("light") {
        return light(&root, &version, &java, &jar, dimension);
    }
    let (sets, seeds) = selection(args)?;
    let quick = args.iter().any(|a| a == "--quick");
    let data_format = data_format(&vanilla)?;
    let agent = order::build_agent(&java, &root.join(".cache/decoration-agent"))?;
    let base = Config {
        java,
        jar,
        dir: root.join(".cache"),
        seed: 0,
        set: Set::Terrain,
        dimension,
        vanilla_data: vanilla.join("data"),
        data_format,
        agent,
        preset,
    };
    for set in sets {
        for seed in &seeds {
            let dir = |name: &str| {
                root.join(".cache")
                    .join(format!("reference-{version}-{name}"))
            };
            let forward = Config {
                dir: dir("forward"),
                seed: *seed,
                set,
                ..base.clone()
            };
            let reverse = Config {
                dir: dir("reverse"),
                ..forward.clone()
            };
            record_one(&forward, &reverse, &vanilla, &version, quick)?;
        }
    }
    if set.is_none() && preset.is_none() {
        light(&root, &version, &base.java, &base.jar, dimension)?;
    }
    Ok(())
}

/// Makes the `light` set of a dimension from its `features` set, which is not generated anew.
fn light(root: &Path, version: &str, java: &str, jar: &Path, dimension: Dimension) -> Result<()> {
    let scratch = root
        .join(".cache")
        .join(format!("reference-{version}-relight"));
    let vanilla = root.join("data/vanilla").join(version);
    relight::run(
        java,
        jar,
        &scratch,
        &dimension.reference_dir(&vanilla),
        dimension,
    )
}

/// The sets and seeds that the flags pick; all of them without flags.
fn selection(args: &[String]) -> Result<(Vec<Set>, Vec<i64>)> {
    let sets: Vec<Set> = match flag_value(args, "--set") {
        None => Set::ALL.to_vec(),
        Some(name) => vec![
            Set::ALL
                .into_iter()
                .find(|s| s.name() == name)
                .with_context(|| {
                    format!("unknown set {name:?}: terrain, features, structures or light")
                })?,
        ],
    };
    let seeds: Vec<i64> = match flag_value(args, "--seed") {
        None => plan::SEEDS.to_vec(),
        Some(s) => vec![s.parse().with_context(|| format!("{s:?} is not a seed"))?],
    };
    Ok((sets, seeds))
}

fn record_one(
    forward: &Config,
    reverse: &Config,
    vanilla: &Path,
    version: &str,
    quick: bool,
) -> Result<()> {
    eprintln!(
        "{} {}: finding the spawn point",
        forward.set.name(),
        forward.seed
    );
    let spawn = run::probe_spawn(forward)?;
    let mut batches = plan::batches(forward.seed, spawn, quick);
    if forward.set == Set::Structures && !quick && forward.preset.is_none() {
        batches.extend(landmarks::batches(forward.dimension.id, forward.seed));
    }
    let reversed: Vec<_> = batches.iter().rev().copied().collect();
    eprintln!("{} {}: forward run", forward.set.name(), forward.seed);
    let a = run::generate(forward, &batches)?;
    eprintln!("{} {}: reverse run", forward.set.name(), forward.seed);
    let b = run::generate(reverse, &reversed)?;
    let mut out = forward.dimension.reference_dir(vanilla);
    if let Some(preset) = forward.preset {
        out.push(format!("preset_{}", preset.name));
    }
    let out = out.join(forward.set.name()).join(forward.seed.to_string());
    let order = order::read(&forward.order_file(), forward.dimension.id)?;
    let outcome = record::record(
        &forward.world(),
        &reverse.world(),
        &out,
        &batches,
        forward.dimension,
    )?;
    fs::copy(forward.order_file(), out.join(order::ORDER_FILE))?;
    record::write_manifest(
        &out,
        &record::Manifest {
            version,
            set: forward.set,
            dimension: forward.dimension,
            seed: forward.seed,
            spawn_chunk: spawn,
            batches: &batches,
            outcome: &outcome,
            seconds: [a.as_secs_f64(), b.as_secs_f64()],
        },
    )?;
    eprintln!(
        "wrote {}: {} target chunks, {} stored, {} decorated, {} depend on the load order",
        out.display(),
        outcome.targets,
        outcome.stored,
        order.len(),
        outcome.order_dependent.len()
    );
    Ok(())
}

/// The data pack format of the version, from `version.json`.
pub fn data_format(vanilla: &Path) -> Result<u64> {
    let text = fs::read_to_string(vanilla.join("version.json")).context(
        "data/vanilla/<version>/version.json is missing: run `cargo xtask extract-data`",
    )?;
    let value: serde_json::Value = serde_json::from_str(&text)?;
    value["pack_version"]["data_major"]
        .as_u64()
        .context("version.json has no pack_version.data_major")
}

/// The release that `schema/java/version.toml` targets.
pub(crate) fn target_version(root: &Path) -> Result<String> {
    let text = fs::read_to_string(root.join("schema/java/version.toml"))?;
    let value: toml::Value = toml::from_str(&text)?;
    value
        .get("name")
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .context("version.toml has no name")
}
