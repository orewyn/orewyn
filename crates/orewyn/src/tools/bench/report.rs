//! Reports: a table for people and a JSON file for tools.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::tools::bench::analysis::{Analysis, Runs};
use crate::tools::bench::curve::Classified;
use crate::tools::bench::error::BenchError;

/// The table of one scenario: each metric's class, exponent, R² and unit cost.
#[must_use]
pub fn table(a: &Analysis) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}  (one unit = one {})", a.scenario, a.unit);
    let _ = writeln!(
        out,
        "{:<20} {:<24} {:>6} {:>6}  unit cost",
        "metric", "class", "b", "R²"
    );
    for c in &a.curves {
        let (b, r2) = c.fit.map_or_else(
            || ("-".to_owned(), "-".to_owned()),
            |f| (format!("{:.2}", f.exponent), format!("{:.2}", f.r2)),
        );
        let class = Classified {
            class: c.class,
            unclear: c.unclear,
        }
        .to_string();
        let _ = writeln!(
            out,
            "{:<20} {:<24} {:>6} {:>6}  {} {} per {}",
            c.metric,
            class,
            b,
            r2,
            fmt_num(c.unit_cost),
            c.unit,
            a.unit
        );
    }
    for (size, why) in &a.invalid {
        let _ = writeln!(out, "INVALID run at size {size}: {why}");
    }
    if let Some(size) = a.queue_full_at {
        let _ = writeln!(out, "the status queue fills at size {size}");
    }
    for f in &a.codec_failures {
        let _ = writeln!(out, "CODEC FAILURE: {f}");
    }
    let hashes: Vec<String> = a
        .schedule_hashes
        .iter()
        .map(|(s, h)| format!("{s}:{h:016x}"))
        .collect();
    let _ = writeln!(out, "schedule hashes: {}", hashes.join(" "));
    out
}

fn fmt_num(v: f64) -> String {
    if v != 0.0 && v.abs() < 0.01 {
        format!("{v:.2e}")
    } else {
        format!("{v:.3}")
    }
}

/// Writes the analysis and the runs to `target/orewyn-bench/reports/`.
///
/// # Errors
///
/// Fails if the file cannot be written.
pub fn write_json(root: &Path, a: &Analysis, runs: &Runs) -> Result<PathBuf, BenchError> {
    let dir = root.join("target/orewyn-bench/reports");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{}.json", a.scenario.replace(':', "-")));
    let doc = serde_json::json!({ "analysis": a, "runs": runs });
    std::fs::write(
        &path,
        serde_json::to_vec_pretty(&doc).map_err(|e| BenchError::Format(e.to_string()))?,
    )?;
    Ok(path)
}
