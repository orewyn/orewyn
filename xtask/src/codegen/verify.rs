//! Checks on the schema: names resolve, IDs are unique, and the packets
//! match the vanilla packets report when it is present.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};

use super::schema;

/// Every named type exists, and names are unique.
pub fn check_names(schema: &schema::Schema) -> Result<()> {
    let mut defined = BTreeSet::new();
    for t in &schema.types {
        ensure!(
            defined.insert(t.name().to_owned()),
            "type {} is defined twice",
            t.name()
        );
    }
    let mut field_lists: Vec<&[schema::Field]> = Vec::new();
    let mut used = Vec::new();
    for t in &schema.types {
        match t {
            schema::TypeDef::Struct { fields, .. } => field_lists.push(fields),
            schema::TypeDef::Union {
                variants,
                fallback,
                tag,
                ..
            } => {
                tag.names(&mut used);
                field_lists.extend(variants.iter().map(|v| v.fields.as_slice()));
                field_lists.extend(fallback.iter().map(|f| f.fields.as_slice()));
            }
            schema::TypeDef::Enum { .. } | schema::TypeDef::RegistryId { .. } => {}
        }
    }
    field_lists.extend(schema.packets.iter().map(|p| p.fields.as_slice()));
    for f in field_lists.iter().flat_map(|l| l.iter()) {
        f.ty.names(&mut used);
    }
    for name in used {
        ensure!(
            defined.contains(&name),
            "type {name} is used but not defined in types.toml"
        );
    }
    let mut seen = BTreeSet::new();
    for p in &schema.packets {
        let rust_name = super::emit::camel(p.name.trim_start_matches("minecraft:"));
        ensure!(
            !defined.contains(&rust_name),
            "packet {} has the Rust name {rust_name}, which a type in types.toml already has",
            p.name
        );
        ensure!(
            seen.insert((&p.state, &p.direction, p.id)),
            "two packets share {} {} {:#04x}",
            p.state,
            p.direction,
            p.id
        );
    }
    Ok(())
}

/// When the vanilla packets report exists, every packet of every state in
/// the schema must match it: same names, same IDs, none missing.
pub fn verify_against_report(root: &Path, version: &str, schema: &schema::Schema) -> Result<()> {
    let path: PathBuf = root
        .join("data/vanilla")
        .join(version)
        .join("reports/packets.json");
    let Ok(text) = fs::read_to_string(&path) else {
        eprintln!(
            "note: {} not found; run `cargo xtask extract-data` to check packet IDs against it",
            path.display()
        );
        return Ok(());
    };
    let report: BTreeMap<String, BTreeMap<String, BTreeMap<String, serde_json::Value>>> =
        serde_json::from_str(&text)?;
    let mut problems = Vec::new();
    for (state, dirs) in &report {
        let in_schema = schema.packets.iter().any(|p| &p.state == state);
        if !in_schema {
            // ponytail: a state with no schema file is skipped while the schema
            // grows; make this an error once every state exists.
            eprintln!("note: state {state} is not in the schema yet");
            continue;
        }
        // ponytail: an incomplete state may leave packets out while the
        // schema grows; drop the flag once the state is complete.
        let partial = schema.incomplete.contains(state);
        let mut left_out = 0;
        for (dir, packets) in dirs {
            for (name, info) in packets {
                let id = info["protocol_id"].as_i64().context("protocol_id")?;
                match schema
                    .packets
                    .iter()
                    .find(|p| &p.state == state && &p.direction == dir && &p.name == name)
                {
                    None if partial => left_out += 1,
                    None => problems.push(format!("{state} {dir} {name} ({id:#04x}) is missing")),
                    Some(p) if i64::from(p.id) != id => {
                        problems.push(format!(
                            "{state} {dir} {name} has ID {:#04x}, the report says {id:#04x}",
                            p.id
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
        if left_out > 0 {
            eprintln!(
                "note: state {state} is incomplete: {left_out} packets are not in the schema yet"
            );
        }
    }
    for p in &schema.packets {
        let known = report
            .get(&p.state)
            .and_then(|d| d.get(&p.direction))
            .is_some_and(|m| m.contains_key(&p.name));
        if !known {
            problems.push(format!(
                "{} {} {} is not in the report",
                p.state, p.direction, p.name
            ));
        }
    }
    if !problems.is_empty() {
        bail!(
            "the schema does not match {}:\n  {}",
            path.display(),
            problems.join("\n  ")
        );
    }
    Ok(())
}
