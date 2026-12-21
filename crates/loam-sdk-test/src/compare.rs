//! The scope comparison and the reload check, and what a failure says.

use std::fs;
use std::path::PathBuf;

use crate::config::ScopeKind;
use crate::package::Staged;
use crate::run::RunResult;

/// Where the replays of failed tests go: `target/replays/<test>-<run>.loamrpl`.
pub fn replay_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| PathBuf::from("target"), PathBuf::from)
        .join("replays")
}

/// Saves the recording, the config and the packages of a run, and returns the replay's path.
pub fn save(test: &str, label: &str, run: &RunResult, staged: &Staged) -> PathBuf {
    let dir = replay_dir();
    let stem = format!(
        "{}-{label}",
        test.replace(|c: char| !c.is_alphanumeric() && c != '_' && c != '-', "_")
    );
    let plugins = dir.join(format!("{stem}-plugins"));
    let _ = fs::create_dir_all(&plugins);
    for entry in fs::read_dir(&staged.dir).into_iter().flatten().flatten() {
        let _ = fs::copy(entry.path(), plugins.join(entry.file_name()));
    }
    let config = run.config.replace(
        &staged.dir.display().to_string(),
        &plugins.display().to_string(),
    );
    let _ = fs::write(dir.join(format!("{stem}.toml")), config);
    let replay = dir.join(format!("{stem}.loamrpl"));
    let _ = fs::write(&replay, &run.replay);
    replay
}

/// Saves a run only when `keep` is set; returns the path it would have.
pub fn save_if(test: &str, label: &str, run: &RunResult, staged: &Staged, keep: bool) -> PathBuf {
    if keep {
        return save(test, label, run, staged);
    }
    replay_dir().join(format!("{test}-{label}.loamrpl"))
}

/// The failure of a scope comparison.
#[must_use]
pub fn scope_failure(
    plugin_ids: &[String],
    scope: ScopeKind,
    base: &RunResult,
    other: &RunResult,
    replays: (&PathBuf, &PathBuf),
) -> Option<String> {
    let diff = base.log.first_difference(&other.log)?;
    let show = |o: &Option<crate::observe::Observation>| {
        o.as_ref()
            .map_or_else(|| "(nothing)".to_owned(), ToString::to_string)
    };
    Some(format!(
        "the declaration is wrong: {} declare{} `{}` in [scaling] safe, but the scenario gives different results at {} scope than at instance scope.\n\
         first difference:\n  at instance scope: {}\n  at {} scope:    {}\n\
         replays:\n  instance: {}\n  {}: {}\n\
         Different results mean that the scope declaration is wrong: fix the plugin or remove `{}` from [scaling] safe. See docs/guides/sdk/scopes.md",
        plugin_ids.join(", "),
        if plugin_ids.len() == 1 { "s" } else { "" },
        scope.name(),
        scope.name(),
        show(&diff.left),
        scope.name(),
        show(&diff.right),
        replays.0.display(),
        scope.name(),
        replays.1.display(),
        scope.name(),
    ))
}

/// The failure of the reload check.
#[must_use]
pub fn reload_failure(
    base: &RunResult,
    reloaded: &RunResult,
    replays: (&PathBuf, &PathBuf),
) -> Option<String> {
    let diff = base.log.first_difference(&reloaded.log)?;
    let show = |o: &Option<crate::observe::Observation>| {
        o.as_ref()
            .map_or_else(|| "(nothing)".to_owned(), ToString::to_string)
    };
    Some(format!(
        "the reload changed what players see: the save or restore hook of the plugin lost state.\n\
         first difference:\n  without the reload: {}\n  with the reload:    {}\n\
         replays:\n  without: {}\n  with: {}\n\
         Check the `#[loam::save]` and `#[loam::restore]` methods (docs/guides/sdk/reload.md).",
        show(&diff.left),
        show(&diff.right),
        replays.0.display(),
        replays.1.display(),
    ))
}
