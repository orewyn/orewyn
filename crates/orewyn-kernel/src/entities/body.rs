//! Which mobs have a body that the core runs: the vanilla ones, and those of plugins that
//! were spawned with one ([ADR-0560](../../../../docs/adr/ADR-0560-mob-bodies.md)).

use super::Entity;
use super::walkers::ANCHORED;

impl Entity {
    /// Whether it can be hurt, led and dressed by the rules of the core.
    pub(crate) const fn has_body(&self) -> bool {
        !self.steered && (self.owner.is_none() || self.body.is_some())
    }

    /// Whether it is a plugin's mob that was spawned with a body.
    pub(crate) const fn has_plugin_body(&self) -> bool {
        !self.steered && self.body.is_some()
    }

    /// Whether nothing moves it but what places it.
    pub(crate) fn is_anchored(&self) -> bool {
        self.kind.info().is_some_and(|k| ANCHORED.contains(&k.name))
    }
}
