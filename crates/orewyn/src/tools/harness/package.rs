//! The packages of a run: the one under test and the others.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::tools::harness::scenario::Plan;

/// A folder of packages that goes away when this is dropped.
pub struct Staged {
    /// The private folder that holds `dir`, `save` and `database`. It goes away with this.
    _root: TempDir,
    /// The folder that is `plugins.dir`.
    pub dir: PathBuf,
    /// Where the default world is saved when the scenario keeps its players. It is
    /// not in `dir`: that is the plugin folder of the instance.
    pub save: PathBuf,
    /// The folder of the plugins' `SQLite` database. It is not in `dir` either.
    pub database: PathBuf,
    /// The ID of every plugin of every package.
    pub ids: Vec<String>,
    /// The package under test, and its copy in `dir`.
    pub under_test: Option<(PathBuf, PathBuf)>,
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
    let root = private_folder().map_err(|e| e.to_string())?;
    let dir = root.path().join("plugins");
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let mut all = plan.packages.clone();
    let test_path = match (&plan.tested, plan.under_test) {
        (Some(p), _) => Some(p.clone()),
        (None, true) => Some(under_test()?),
        (None, false) => None,
    };
    all.extend(test_path.clone());
    let mut staged_test = None;
    let mut ids = Vec::new();
    for (i, path) in all.iter().enumerate() {
        let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifests = crate::plugin::manifests_from_wasm(&bytes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        for m in &manifests {
            // Two packages with one plugin make one config table: the instance refuses them.
            if !ids.contains(&m.id.to_string()) {
                ids.push(m.id.to_string());
            }
        }
        let copy = dir.join(format!("{i}-{}", file_name(path)));
        if test_path.as_deref() == Some(path.as_path()) {
            staged_test = Some((path.clone(), copy.clone()));
        }
        fs::write(copy, bytes).map_err(|e| e.to_string())?;
    }
    Ok(Staged {
        save: root.path().join("save"),
        database: root.path().join("database"),
        _root: root,
        dir,
        ids,
        under_test: staged_test,
    })
}

/// A new folder with a random name that only this user can open. So another user of the machine
/// cannot put a package into it or swap one.
fn private_folder() -> std::io::Result<TempDir> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("orewyn-harness-");
    #[cfg(unix)]
    builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
    builder.tempdir()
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
        let manifest = "id = \"test:twice\"\nversion = \"0.1.0\"\n";
        let wasm = crate::plugin::wasm_with_manifests(b"\0asm\x01\0\0\0", manifest);
        let path = std::env::temp_dir().join(format!("orewyn-twice-{}.wasm", std::process::id()));
        fs::write(&path, wasm).unwrap();
        let mut plan = Plan::new("twice");
        plan.packages = vec![path.clone(), path.clone()];
        let staged = stage(&plan);
        fs::remove_file(&path).unwrap();
        assert_eq!(staged.unwrap().ids, ["test:twice"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_at_a_guessable_name_is_not_used() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let victim = tempfile::tempdir().unwrap();
        let planted: Vec<PathBuf> = (0..8)
            .map(|n| format!("orewyn-harness-{}-{n}", std::process::id()))
            .map(|name| std::env::temp_dir().join(name))
            .collect();
        for link in &planted {
            symlink(victim.path(), link).unwrap();
        }
        let mut plan = Plan::new("planted");
        let wasm = crate::plugin::wasm_with_manifests(
            b"\0asm\x01\0\0\0",
            "id = \"test:planted\"\nversion = \"0.1.0\"\n",
        );
        let package = victim.path().join("planted.wasm");
        fs::write(&package, wasm).unwrap();
        plan.packages = vec![package];
        let staged = stage(&plan);
        for link in &planted {
            fs::remove_file(link).unwrap();
        }
        let staged = staged.unwrap();
        assert!(!planted.iter().any(|link| staged.dir.starts_with(link)));
        assert_eq!(fs::read_dir(victim.path()).unwrap().count(), 1);
        // The folder around it keeps other users out.
        let root = staged.dir.parent().unwrap();
        assert_eq!(
            fs::metadata(root).unwrap().permissions().mode() & 0o777,
            0o700
        );
        assert_eq!(staged.save.parent(), Some(root));
        assert_eq!(staged.database.parent(), Some(root));
    }
}
