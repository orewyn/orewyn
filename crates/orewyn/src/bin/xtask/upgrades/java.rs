//! The Java installations of this machine.

use std::fs;

use anyhow::{Result, bail};

use crate::extract_data::generator::java_major;

/// Where Linux distributions and manual installs put JDKs.
const JDK_DIRS: [&str; 2] = ["/usr/lib/jvm", "/opt/jdk"];

/// The oldest installed Java of at least `required`: old servers are safest on
/// a Java close to the one they were made for. `preferred` wins if it fits.
pub fn find(required: u32, preferred: Option<&str>) -> Result<String> {
    let fits = |java: &str| java_major(java).ok().filter(|major| *major >= required);
    if let Some(java) = preferred
        && fits(java).is_some()
    {
        return Ok(java.to_owned());
    }
    let mut found: Vec<(u32, String)> = candidates()
        .into_iter()
        .filter_map(|java| fits(&java).map(|major| (major, java)))
        .collect();
    found.sort_by_key(|(major, _)| *major);
    match found.into_iter().next() {
        Some((_, java)) => Ok(java),
        None => bail!("no Java {required} or newer found; install one or pass --java"),
    }
}

fn candidates() -> Vec<String> {
    let mut out: Vec<String> = std::env::var("JAVA").ok().into_iter().collect();
    out.push("java".to_owned());
    for dir in JDK_DIRS {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut found: Vec<String> = entries
            .flatten()
            .map(|e| e.path().join("bin/java"))
            .filter(|java| java.is_file())
            .filter_map(|java| java.to_str().map(str::to_owned))
            .collect();
        found.sort();
        out.append(&mut found);
    }
    out
}
