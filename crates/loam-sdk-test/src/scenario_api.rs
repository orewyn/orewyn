//! The builder that a test writes, and the run that it starts.

use std::path::PathBuf;

use crate::compare;
use crate::config::ScopeKind;
use crate::package::{self, Staged};
use crate::run::{self, RunResult};
use crate::scenario::{Action, Plan, Scripted};
use crate::view::View;

/// The inputs of a test. See the [crate](crate) docs.
pub struct Scenario {
    pub(crate) plan: Plan,
    every_scope: bool,
}

impl Default for Scenario {
    fn default() -> Self {
        Self::new()
    }
}

impl Scenario {
    /// An empty scenario, named after the running test.
    #[must_use]
    pub fn new() -> Self {
        let name = std::thread::current()
            .name()
            .unwrap_or("scenario")
            .to_owned();
        Self {
            plan: Plan::new(&name),
            every_scope: false,
        }
    }

    /// The seed of the scenario.
    #[must_use]
    pub const fn seed(mut self, seed: u64) -> Self {
        self.plan.seed = seed;
        self
    }

    /// Loads the package that `cargo loam build` wrote (`LOAM_PACKAGE`).
    #[must_use]
    pub const fn plugin_under_test(mut self) -> Self {
        self.plan.under_test = true;
        self
    }

    /// Loads another package, by path.
    #[must_use]
    pub fn plugin(mut self, package: impl Into<PathBuf>) -> Self {
        self.plan.packages.push(package.into());
        self
    }

    /// Loads the package of another crate of the same workspace, by crate name:
    /// `cargo loam test` builds them all and sets `LOAM_PACKAGE_DIR`.
    #[must_use]
    pub fn sibling(mut self, crate_name: &str) -> Self {
        let dir = std::env::var_os("LOAM_PACKAGE_DIR")
            .map(PathBuf::from)
            .unwrap_or_default();
        self.plan
            .packages
            .push(dir.join(format!("{crate_name}.wasm")));
        self
    }

    /// The worlds of the instance; the first is where players join. A name without a
    /// namespace is in `loam:`.
    #[must_use]
    pub fn worlds<I, S>(mut self, worlds: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.plan.worlds = worlds.into_iter().map(Into::into).collect();
        self
    }

    /// The plugin that generates the chunks of every world (`generator = "..."`), so that players
    /// receive chunks. Without it the worlds are void and send none.
    #[must_use]
    pub fn generator(mut self, plugin_id: &str) -> Self {
        self.plan.generator = Some(plugin_id.to_owned());
        self
    }

    /// A player reads the block at a position, as its client holds it, at the start of a step.
    /// The log gets a `block` observation, `x,y,z name[properties]`, or `unloaded`.
    #[must_use]
    pub fn observe_block(self, step: u64, player: &str, x: i32, y: i32, z: i32) -> Self {
        self.at(step, player, Action::ObserveBlock(x, y, z))
    }

    /// A simulated player that joins when the run starts.
    #[must_use]
    pub fn player(mut self, name: &str) -> Self {
        self.plan.players.push(name.to_owned());
        self
    }

    /// The length of the run, in steps. A step lasts three server ticks.
    #[must_use]
    pub const fn steps(mut self, steps: u64) -> Self {
        self.plan.steps = steps;
        self
    }

    /// A player does something at the start of a step.
    #[must_use]
    pub fn at(mut self, step: u64, player: &str, action: Action) -> Self {
        self.plan
            .script
            .push((step, Scripted::Act(player.to_owned(), action)));
        self
    }

    /// A client asks the server list at the start of a step.
    #[must_use]
    pub fn status_at(mut self, step: u64) -> Self {
        self.plan.script.push((step, Scripted::Status));
        self
    }

    /// Reloads the plugin under test at a step, between two ticks. The harness then
    /// compares the run with a run that has no reload.
    #[must_use]
    pub const fn reload_at(mut self, step: u64) -> Self {
        self.plan.reload_at = Some(step);
        self
    }

    /// Runs the scenario at instance scope and at each scope of `[scaling] safe`.
    #[must_use]
    pub const fn at_every_declared_scope(mut self) -> Self {
        self.every_scope = true;
        self
    }

    /// Runs the scenario and calls `check` with what the players saw at instance
    /// scope. Panics, with a message that says what is wrong, when a check fails.
    ///
    /// # Panics
    ///
    /// That is how a test fails.
    #[allow(clippy::panic, reason = "a failed test panics")]
    pub fn assert(self, check: impl FnOnce(&View)) {
        match self.execute() {
            Ok(base) => check(&View { log: base.log }),
            Err(message) => panic!("{message}"),
        }
    }

    /// Runs the scenario and returns the observation log, or the failure text.
    ///
    /// # Errors
    ///
    /// A wrong declaration, a broken reload, a plugin that trapped, or an
    /// instance that did not start.
    pub fn execute(self) -> Result<RunResult, String> {
        let staged = package::stage(&self.plan)?;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        rt.block_on(self.all_runs(&staged))
    }

    async fn all_runs(&self, staged: &Staged) -> Result<RunResult, String> {
        let name = &self.plan.name;
        let mut plain = self.plan.clone();
        plain.reload_at = None;
        let base = run::run(&plain, staged, ScopeKind::Instance).await?;
        let base_replay = compare::save_if(name, "instance", &base, staged, false);
        trapped(&base, staged, name)?;
        if self.every_scope {
            self.scopes(staged, &base, &base_replay).await?;
        }
        if self.plan.reload_at.is_some() {
            let reloaded = run::run(&self.plan, staged, ScopeKind::Instance).await?;
            trapped(&reloaded, staged, name)?;
            let again = compare::save(name, "reload", &reloaded, staged);
            let first = compare::save(name, "no-reload", &base, staged);
            if let Some(m) = compare::reload_failure(&base, &reloaded, (&first, &again)) {
                return Err(m);
            }
        }
        Ok(base)
    }

    async fn scopes(
        &self,
        staged: &Staged,
        base: &RunResult,
        base_replay: &std::path::Path,
    ) -> Result<(), String> {
        let name = &self.plan.name;
        let mut plain = self.plan.clone();
        plain.reload_at = None;
        for declared in &staged.declared {
            let scope = match declared.as_str() {
                "world" => ScopeKind::World,
                "region" => ScopeKind::Region,
                _ => continue,
            };
            let other = run::run(&plain, staged, scope).await?;
            trapped(&other, staged, name)?;
            let replay = compare::save(name, scope.name(), &other, staged);
            let first = compare::save(name, "instance", base, staged);
            let _ = base_replay;
            let ids: Vec<String> = staged.test_ids.clone();
            if let Some(m) = compare::scope_failure(&ids, scope, base, &other, (&first, &replay)) {
                return Err(m);
            }
        }
        Ok(())
    }
}

/// A plugin that the host turned off fails the test with the host's reason.
fn trapped(run: &RunResult, staged: &Staged, test: &str) -> Result<(), String> {
    let Some((plugin, why)) = run.disabled.first() else {
        return Ok(());
    };
    let replay = compare::save(test, "trap", run, staged);
    Err(format!(
        "the plugin {plugin} was turned off during the run: {why}\nreplay: {}",
        replay.display()
    ))
}
