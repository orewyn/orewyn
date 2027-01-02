//! The builder that a test writes, and the run that it starts.
//!
//! test surface: what a plugin author writes in a test.

use std::path::PathBuf;

use crate::tools::harness::package;
use crate::tools::harness::run::RunResult;
use crate::tools::harness::scenario::{Action, Plan, PlayerStorage, Scripted, world_ids};
use crate::tools::harness::verdict;
use crate::tools::harness::view::View;

/// The inputs of a test. See the [crate](crate) docs.
pub struct Scenario {
    pub(crate) plan: Plan,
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
        }
    }

    /// The seed of the scenario.
    #[must_use]
    pub const fn seed(mut self, seed: u64) -> Self {
        self.plan.seed = seed;
        self
    }

    /// Loads the package that `cargo orewyn build` wrote (`OREWYN_PACKAGE`).
    #[must_use]
    pub const fn plugin_under_test(mut self) -> Self {
        self.plan.under_test = true;
        self
    }

    /// The plugin under test is the package at `package`, not the one of `OREWYN_PACKAGE`: for a
    /// test of a package that `cargo orewyn test` did not build.
    #[must_use]
    pub fn package_under_test(mut self, package: impl Into<PathBuf>) -> Self {
        self.plan.tested = Some(package.into());
        self
    }

    /// Loads another package, by path.
    #[must_use]
    pub fn plugin(mut self, package: impl Into<PathBuf>) -> Self {
        self.plan.packages.push(package.into());
        self
    }

    /// Loads the package of another crate of the same workspace, by crate name:
    /// `cargo orewyn test` builds them all and sets `OREWYN_PACKAGE_DIR`.
    #[must_use]
    pub fn sibling(mut self, crate_name: &str) -> Self {
        let dir = std::env::var_os("OREWYN_PACKAGE_DIR")
            .map(PathBuf::from)
            .unwrap_or_default();
        self.plan
            .packages
            .push(dir.join(format!("{crate_name}.wasm")));
        self
    }

    /// The worlds of the instance. Players join the first one. A name without a namespace is in
    /// `orewyn:`.
    #[must_use]
    pub fn worlds<I, S>(mut self, worlds: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.plan.worlds = worlds.into_iter().map(Into::into).collect();
        self
    }

    /// The instance keeps its players, as one with a saved default world does. So a plugin can
    /// store values on them (`ctx.player_data`). Each run starts with players who were never there.
    /// The values stay across [`Scenario::reload_at`].
    #[must_use]
    pub const fn keep_players(mut self) -> Self {
        self.plan.player_storage = PlayerStorage::DefaultWorld;
        self
    }

    /// The plugin that generates the chunks of every world (`generator = "..."`), so that players
    /// receive chunks. Without it the worlds are void and send none.
    #[must_use]
    pub fn generator(mut self, plugin_id: &str) -> Self {
        self.plan.generator = Some(plugin_id.to_owned());
        self
    }

    /// Every world has `vanilla:physics`, which `collide` and the block rays of a plugin
    /// need. Without it moves are trusted.
    #[must_use]
    pub const fn physics(mut self) -> Self {
        self.plan.physics = true;
        self
    }

    /// How many chunks the players see to each side, 2 without this. A map covers more.
    #[must_use]
    pub const fn view_distance(mut self, chunks: u8) -> Self {
        self.plan.view_distance = chunks;
        self
    }

    /// Turns a part of vanilla survival off, such as `vanilla:redstone`, as `"vanilla:redstone" =
    /// false` in `[plugins]` does, for a plugin that takes its place.
    #[must_use]
    pub fn without(mut self, part: &str) -> Self {
        self.plan.without.push(part.to_owned());
        self
    }

    /// One world of the scenario has its own generator and world seed, such as `fallow:world-gen`.
    /// Name it in [`Scenario::worlds`] too. The players join the first world, so a world that only
    /// the plugin asks about costs no chunks.
    #[must_use]
    pub fn generated_world(mut self, world: &str, generator: &str, seed: i64) -> Self {
        let id = world_ids(&[world.to_owned()]).concat();
        self.plan.generated.push((id, generator.to_owned(), seed));
        self
    }

    /// One world of the scenario has this dimension type, such as `minecraft:the_end`, and not
    /// the overworld. Name it in [`Scenario::worlds`] too, or name `orewyn:world`. An
    /// [`Scenario::arena`] floor is made for an overworld, so give the world no arena.
    #[must_use]
    pub fn dimension(mut self, world: &str, dimension: &str) -> Self {
        let id = world_ids(&[world.to_owned()]).concat();
        self.plan.dimensions.push((id, dimension.to_owned()));
        self
    }

    /// A player reads the block at a position, as its client holds it, at the start of a step.
    /// The log gets a `block` observation, `x,y,z name[properties]`, or `unloaded`.
    #[must_use]
    pub fn observe_block(self, step: u64, player: &str, x: i32, y: i32, z: i32) -> Self {
        self.at(step, player, Action::ObserveBlock(x, y, z))
    }

    /// A player reads the block entity at a position, as its client holds it, at the start of
    /// a step. The log gets its type and the data that the client was told. Read it with [`View::block_entities`](crate::tools::harness::View::block_entities).
    #[must_use]
    pub fn observe_block_entity(self, step: u64, player: &str, x: i32, y: i32, z: i32) -> Self {
        self.at(step, player, Action::ObserveBlockEntity(x, y, z))
    }

    /// A simulated player that joins when the run starts.
    #[must_use]
    pub fn player(mut self, name: &str) -> Self {
        self.plan.players.push(name.to_owned());
        self
    }

    /// Each step lasts one server tick, not three, so that a test can act and look on every
    /// tick. A player who joins at a step acts again from the second step after it.
    #[must_use]
    pub const fn every_tick(mut self) -> Self {
        self.plan.step_ticks = 1;
        self
    }

    /// The length of the run, in steps. A step lasts three server ticks, or one with
    /// [`Scenario::every_tick`].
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

    /// Reloads the plugin under test before the first tick of a step. The harness then
    /// compares the run with a run that has no reload. A reload that the instance rolls back
    /// fails the test.
    #[must_use]
    pub const fn reload_at(mut self, step: u64) -> Self {
        self.plan.reload_at = Some(step);
        self
    }

    /// Restarts the instance before the actions of a step. The players leave and the instance
    /// stops. A new one starts with the same saved worlds, players and database. Those who
    /// were there join it again. Every world is saved, as with [`Scenario::keep_players`]. What
    /// they see on joining is recorded under this step.
    #[must_use]
    pub fn restart_at(mut self, step: u64) -> Self {
        self.plan.script.push((step, Scripted::Restart));
        self
    }

    /// Runs the scenario and calls `check` with what the players saw. Panics, with a message that says what is wrong, when a check fails.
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
    /// A broken or rolled back reload, a plugin that trapped, or an
    /// instance that did not start.
    pub fn execute(self) -> Result<RunResult, String> {
        let staged = package::stage(&self.plan)?;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        rt.block_on(verdict::all_runs(&self.plan, &staged))
    }
}
