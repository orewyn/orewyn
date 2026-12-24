//! The parts of a [`Scenario`] that say who the players are and what the admin set.

use crate::tools::harness::scenario_api::Scenario;

impl Scenario {
    /// The brand and the `minecraft:register` channels that a player's client
    /// sends. Without this call the client says it is `vanilla` with no channels.
    #[must_use]
    pub fn client(mut self, player: &str, brand: &str, channels: &[&str]) -> Self {
        let persona = self.plan.personas.entry(player.to_owned()).or_default();
        persona.brand = Some(brand.to_owned());
        persona.channels = channels.iter().map(|c| (*c).to_owned()).collect();
        self
    }

    /// Makes a player an operator with this level (1 to 4), as `ops.json` does.
    #[must_use]
    pub fn operator(mut self, player: &str, level: u8) -> Self {
        let persona = self.plan.personas.entry(player.to_owned()).or_default();
        persona.operator = level;
        self
    }

    /// Sets one value of a plugin's `config.toml`, as an admin does.
    #[must_use]
    pub fn setting(mut self, plugin_id: &str, key: &str, value: &str) -> Self {
        self.plan
            .settings
            .push((plugin_id.to_owned(), key.to_owned(), value.to_owned()));
        self
    }
}
