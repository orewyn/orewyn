//! The packages of a run: the one under test and the others.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::tools::harness::scenario::Plan;

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A folder of packages that goes away with it.
pub struct Staged {
    /// The folder that is `plugins.dir`.
    pub dir: PathBuf,
    /// Where the default world is saved when the scenario keeps its players. It goes away
    /// with `dir`, and is not in it: that is the plugin folder of the instance.
    pub save: PathBuf,
    /// The ID of every plugin of every package.
    pub ids: Vec<String>,
    /// The ID of every plugin of the package under test.
    pub test_ids: Vec<String>,
    /// The scopes that the plugin under test declares in `[scaling] safe`.
    pub declared: Vec<String>,
    /// The package under test, and its copy in `dir`.
    pub under_test: Option<(PathBuf, PathBuf)>,
}

impl Drop for Staged {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
        let _ = fs::remove_dir_all(&self.save);
    }
}

/// The package that `cargo orewyn test` built: `OREWYN_PACKAGE`.
///
/// # Errors
///
/// When the variable is not set: run the test with `cargo orewyn test`.
pub fn under_test() -> Result<PathBuf, String> {
    std::env::var_os("OREWYN_PACKAGE")
        .map(PathBuf::from)
        .ok_or_else(|| {
            "OREWYN_PACKAGE is not set: run the tests with `cargo orewyn test`".to_owned()
        })
}

/// Copies the packages of the plan into a new folder and reads their manifests.
///
/// # Errors
///
/// A package that cannot be read or has a bad manifest.
pub fn stage(plan: &Plan) -> Result<Staged, String> {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("orewyn-harness-{}-{n}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut all = plan.packages.clone();
    let test_path = match (&plan.tested, plan.under_test) {
        (Some(p), _) => Some(p.clone()),
        (None, true) => Some(under_test()?),
        (None, false) => None,
    };
    all.extend(test_path.clone());
    let mut staged_test = None;
    let (mut ids, mut test_ids, mut declared) = (Vec::new(), Vec::new(), Vec::new());
    for (i, path) in all.iter().enumerate() {
        let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifests = crate::plugin::manifests_from_wasm(&bytes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        for m in &manifests {
            // Two packages with one plugin make one config table: the instance refuses them.
            if !ids.contains(&m.id.to_string()) {
                ids.push(m.id.to_string());
            }
            if test_path.as_deref() == Some(path.as_path()) {
                test_ids.push(m.id.to_string());
                declared.extend(m.scaling.safe.iter().filter(|s| *s != "instance").cloned());
            }
        }
        let copy = dir.join(format!("{i}-{}", file_name(path)));
        if test_path.as_deref() == Some(path.as_path()) {
            staged_test = Some((path.clone(), copy.clone()));
        }
        fs::write(copy, bytes).map_err(|e| e.to_string())?;
    }
    declared.sort();
    declared.dedup();
    Ok(Staged {
        save: dir.with_extension("save"),
        dir,
        ids,
        test_ids,
        declared,
        under_test: staged_test,
    })
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "plugin.wasm".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The same package with one more custom section, so that the host sees a
/// changed file and reloads it. The code does not change.
#[must_use]
pub fn touched(bytes: &[u8], n: u64) -> Vec<u8> {
    let name = b"orewyn:harness";
    let data = n.to_le_bytes();
    let body_len = 1 + name.len() + data.len();
    let mut out = bytes.to_vec();
    out.push(0);
    out.push(u8::try_from(body_len).unwrap_or(0));
    out.push(u8::try_from(name.len()).unwrap_or(0));
    out.extend_from_slice(name);
    out.extend_from_slice(&data);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_of_two_packages_has_one_config_table() {
        let manifest = "id = \"test:twice\"\nversion = \"0.1.0\"\nkind = \"extension\"\n";
        let wasm = crate::plugin::wasm_with_manifests(b"\0asm\x01\0\0\0", manifest);
        let path = std::env::temp_dir().join(format!("orewyn-twice-{}.wasm", std::process::id()));
        fs::write(&path, wasm).unwrap();
        let mut plan = Plan::new("twice");
        plan.packages = vec![path.clone(), path.clone()];
        let staged = stage(&plan);
        fs::remove_file(&path).unwrap();
        assert_eq!(staged.unwrap().ids, ["test:twice"]);
    }
}
