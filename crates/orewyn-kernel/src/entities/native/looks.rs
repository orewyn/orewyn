//! What the provider of a world's mobs sets on how one looks
//! ([ADR-0726](../../../../../docs/adr/ADR-0726-the-provider-of-mobs-sets-how-they-look.md)).

use orewyn_shared::world::mobs::{MobLooks, MobTarget};
use orewyn_shared::world::tag::Tag;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::appearance::mob_looks;
use crate::model::{Hooked, MetadataValue};
use orewyn_contracts::logs::{self, Quote};

/// The indices of vanilla 26.4.1 that name whom a guardian's beam and a frog's tongue reach.
const BEAM: u8 = 17;
const TONGUE: u8 = 19;

impl State {
    /// Points the beam of a guardian or the tongue of a frog at whom `target` names; a
    /// target that is not there is none.
    pub(super) fn point_at(&mut self, id: EntityId, target: MobTarget) {
        let named = match target {
            MobTarget::Keep => return,
            MobTarget::Nobody => None,
            MobTarget::Entity(named) => self.named_target(named),
        };
        let at = named.map(|t| self.uuid_of(t).map_or(Hooked::Object(t.0), Hooked::Player));
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let value = match e.kind.info().map(|k| k.name) {
            Some("guardian" | "elder_guardian") => (BEAM, MetadataValue::Beam(at)),
            Some("frog") => (TONGUE, MetadataValue::Tongue(at)),
            _ => return,
        };
        if !e.metadata.contains(&value) {
            e.describe(vec![value]);
        }
    }

    /// Shows `looks` on the mob `id`. Clients get what changes, and it is saved with the mob.
    pub(super) fn dress(&mut self, id: EntityId, looks: &MobLooks) {
        let looks = self.sit_or_stand(id, looks);
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return;
        };
        let blocks = self.worlds.block_registry();
        let states = blocks.map_or(0, |b| b.state_count());
        let unknown = |tag: &Tag| matches!(tag, Tag::Int(s) if usize::try_from(*s).map_or(true, |s| s >= states));
        let carried = looks.get("carried_block");
        let result = match carried {
            Some(tag) if unknown(tag) => Err("carried_block".to_owned()),
            _ => mob_looks(kind, &e.metadata, &looks),
        };
        let key = match result {
            Ok(changed) => {
                let before = e.peek();
                e.describe(changed);
                return self.sound_shell(id, before);
            }
            Err(key) => key,
        };
        let world = e.world().clone();
        let why = format!("`{key}` of a `{kind}` cannot be that");
        if let Some((plugin, why)) = self.mob_refusal(&world, why) {
            tracing::warn!(
                plugin.id = %plugin,
                exception.message = %why,
                "the looks of a mob refused"
            );
        }
    }

    /// The plugin that runs the mobs of `world` and `why` as its log takes it, to log what
    /// is refused of its answer. `None` when it is not to be logged.
    pub(super) fn mob_refusal(&self, world: &str, why: String) -> Option<(String, String)> {
        let chunks = self.chunks.get(world);
        let mobs = chunks.and_then(|c| c.providers.mobs.as_ref());
        let plugin = mobs.and_then(|m| m.plugin())?;
        let why = logs::quote(plugin, Quote::Refusal, why)?;
        Some((plugin.to_owned(), why))
    }
}
