//! What the mobs of the plugin are, as the core asks.

use orewyn_shared::world::mobs::{
    MobMind, MobRules, Monster, Mount, NativeMobs, RemoteMobs, SpawnList,
};

use super::WasmMobs;

impl NativeMobs for WasmMobs {
    fn plugin(&self) -> Option<&str> {
        Some(&self.plugin)
    }

    fn remote(&self) -> Option<&dyn RemoteMobs> {
        Some(self)
    }

    fn spawns(&self) -> Option<&[SpawnList]> {
        self.bound.get().map(|b| b.spawns.as_slice())
    }

    fn runs(&self, kind: &str) -> bool {
        self.kind(kind).is_some()
    }

    fn mind(&self, _kind: &str, _seed: u64) -> Option<Box<dyn MobMind>> {
        None
    }

    fn eats(&self, kind: &str, item: &str) -> bool {
        self.kind(kind)
            .is_some_and(|t| t.eats.iter().any(|food| food == item))
    }

    fn health(&self, kind: &str, tamed: bool) -> Option<f32> {
        let (wild, owned) = self.kind(kind)?.health?;
        Some(if tamed { owned } else { wild })
    }

    fn bite(&self, kind: &str) -> Option<f32> {
        self.kind(kind)?.bite
    }

    fn monster(&self, kind: &str) -> Option<Monster> {
        self.kind(kind)?.monster
    }

    fn tamed_by(&self, kind: &str) -> Option<&str> {
        let taming = self.kind(kind)?.rules.taming.as_ref()?;
        taming.items.first().map(String::as_str)
    }

    fn mount(&self, kind: &str) -> Option<Mount> {
        self.kind(kind)?.mount.clone()
    }

    fn rules(&self, kind: &str) -> Option<MobRules> {
        // A type that the plugin does not list has none, and so does no rule of vanilla.
        Some(self.kind(kind).map(|t| t.rules.clone()).unwrap_or_default())
    }

    fn wants(&self, kind: &str) -> &[String] {
        self.kind(kind).map_or(&[], |t| &t.wants)
    }

    fn answers_click(&self, kind: &str, item: &str) -> bool {
        self.kind(kind)
            .is_some_and(|t| t.clicks.iter().any(|with| with == item))
    }

    fn leashes(&self, kind: &str) -> bool {
        self.kind(kind).is_some_and(|t| t.leashes)
    }

    fn swells(&self, kind: &str) -> bool {
        self.kind(kind).is_some_and(|t| t.swells)
    }

    fn forages(&self, kind: &str) -> Option<Vec<String>> {
        let kind = self.kind(kind)?;
        (!kind.forages.is_empty()).then(|| kind.forages.clone())
    }
}
