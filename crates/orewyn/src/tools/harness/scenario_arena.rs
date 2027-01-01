//! The parts of a [`Scenario`] that test a mob: the arena, the console and what to watch.
//!
//! test surface: what a plugin author writes in a test.

use crate::tools::harness::scenario::Scripted;
use crate::tools::harness::scenario_api::Scenario;

impl Scenario {
    /// Every world, but a [`Scenario::generated_world`], is an arena: an endless flat floor of stone with `vanilla:physics`, on which
    /// players and mobs stand at `y = 64`. The worlds are lit, so closed rooms are dark, and the
    /// mobs that the plugin of [`Scenario::mobs`] lists spawn there by vanilla's rules. Build walls and pools on it with
    /// [`Scenario::console`] and `setblock` or `fill`. It takes the place of
    /// [`Scenario::generator`].
    #[must_use]
    pub const fn arena(mut self) -> Self {
        self.plan.arena = true;
        self.plan.physics = true;
        self
    }

    /// The plugin that runs the mobs of every world (`mobs = "..."`), a provider of
    /// `orewyn:mobs/api`. Without it no mob appears by itself and a summoned mob stands still.
    #[must_use]
    pub fn mobs(mut self, plugin_id: &str) -> Self {
        self.plan.mobs = Some(plugin_id.to_owned());
        self
    }

    /// The console runs a command at the start of a step. Write the command without its `/`.
    /// `summon` puts a vanilla mob there, `fill` builds a wall, and a command of a plugin makes its
    /// mob.
    #[must_use]
    pub fn console(mut self, step: u64, line: &str) -> Self {
        self.plan
            .script
            .push((step, Scripted::Console(line.to_owned())));
        self
    }

    /// `player` notes, at the end of every step, where each entity that is no player stands.
    /// Read it with [`View::entities`](crate::tools::harness::View::entities) and
    /// [`View::reached`](crate::tools::harness::View::reached). The time limit of a mob is the
    /// number of [`Scenario::steps`].
    #[must_use]
    pub fn watch_entities(mut self, player: &str) -> Self {
        let persona = self.plan.personas.entry(player.to_owned()).or_default();
        persona.watches_entities = true;
        self
    }
}
