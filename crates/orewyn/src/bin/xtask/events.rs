//! Checks and reference for the event sidecar files in `wit/`
//! ([ADR-0035](../../docs/adr/ADR-0035-the-sidecar-event-file.md)).

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Result, bail};
use orewyn::plugin::{MergeRule, SIDECARS, parse_sidecar};

use crate::workspace_root;

/// Every `events.toml` under `wit/` parses, follows the rules of the format
/// and is compiled into the host; no compiled-in file is missing on disk.
pub fn check() -> Result<()> {
    eprintln!("check: event sidecar files");
    let root = workspace_root();
    let mut found = Vec::new();
    collect(&root.join("wit"), &root, &mut found)?;
    let mut problems = Vec::new();
    for path in &found {
        let text = fs::read_to_string(root.join(path))?;
        if let Err(e) = parse_sidecar(&text) {
            problems.push(format!("{path}: {e}"));
        }
        if !SIDECARS.iter().any(|(p, _)| p == path) {
            problems.push(format!("{path}: not listed in SIDECARS of orewyn-plugin"));
        }
    }
    for (path, _) in SIDECARS {
        if !found.iter().any(|f| f == path) {
            problems.push(format!("{path}: listed in SIDECARS but missing in wit/"));
        }
    }
    if !problems.is_empty() {
        bail!("event sidecar problems:\n  {}", problems.join("\n  "));
    }
    Ok(())
}

fn collect(dir: &Path, root: &Path, out: &mut Vec<String>) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(dir)?.collect::<std::io::Result<_>>()?;
    entries.sort_by_key(fs::DirEntry::path);
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            collect(&p, root, out)?;
        } else if p.file_name().is_some_and(|n| n == "events.toml") {
            out.push(p.strip_prefix(root)?.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// `docs/reference/events.md`: every host event with its fields and rules.
pub fn reference(header: &str) -> String {
    let mut out = format!(
        "{header}# Events\n\nThe events that the host raises, from the sidecar files in `wit/`. \
         A plugin that defines an event carries the same tables in its manifest under `[events.defines.\"id\"]`.\n\n\
         Each decision is checked against these tables. The result of an event does not depend on the order of the \
         plugins: decisions sort by kind, band, `events.rank` and plugin ID.\n"
    );
    let mut events: Vec<_> = SIDECARS
        .iter()
        .flat_map(|(_, t)| parse_sidecar(t).map(|s| s.events).unwrap_or_default())
        .collect();
    events.sort_by(|a, b| a.id.cmp(&b.id));
    for e in &events {
        let _ = write!(
            out,
            "\n## `{}`\n\nRaised with a world: {}.\n",
            e.id,
            if e.world { "yes" } else { "no" }
        );
        out.push_str(if e.fields.is_empty() {
            "\nNo field: handlers react to it.\n"
        } else {
            "\n| Field | Type | Merge rule | Kinds | On timeout |\n|---|---|---|---|---|\n"
        });
        for f in &e.fields {
            let kinds: Vec<&str> = f.kinds.iter().map(|k| k.as_str()).collect();
            let _ = writeln!(
                out,
                "| `{}` | {} | {} | {} | {} |",
                f.name,
                format!("{:?}", f.ty).to_lowercase(),
                f.rule.as_str(),
                kinds.join(", "),
                match f.rule {
                    MergeRule::Veto if format!("{:?}", f.timeout) == "Closed" =>
                        "closed: counts as a Cancel",
                    _ =>
                        if format!("{:?}", f.timeout) == "Closed" {
                            "closed"
                        } else {
                            "open: the field keeps its default"
                        },
                }
            );
        }
    }
    out.push_str(RULES);
    out
}

const RULES: &str = "
## Rules

- **Kinds**: Allow (admin band only), Cancel, Override, Set, Modify, Add, Remove, Transform.
- **Modify** computes `clamp((base + sum of adds) * product of multiplies)` in `f64`, truncates toward zero and saturates to the range of the field. Clamps intersect; an empty intersection takes the first clamp.
- **Integers**: a decision value outside the range of an integer field is dropped and logged.
- **Inspector file**: JSON lines, `\"v\": 1`. A state line has `tick`, `event`, `parent`, `type`, `state` and `world`. A decision line has `tick`, `event`, `type` and `decision` with `plugin`, `band`, `field`, `kind`, `value`, `outcome` (`won`, `agreed`, `combined`, `lost`, `dropped`, `timed-out`, `overran`) and `why`. A note line has `tick`, `event`, `type` and `note`.
";
