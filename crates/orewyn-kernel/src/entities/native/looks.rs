//! What the provider of a world's mobs sets on how one looks
//! ([ADR-0726](../../../../../docs/adr/ADR-0726-the-provider-of-mobs-sets-how-they-look.md)).

use orewyn_shared::world::mobs::{MobLooks, MobTarget};
use orewyn_shared::world::tag::Tag;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::appearance::mob_looks;
use crate::model::{Hooked, MetadataValue};
use orewyn_contracts::logs::{self, Quote};

/// The indices of vanilla 26.4.1 that name whom a guardian's beam, a frog's tongue and the
/// heads of the Wither reach.
const BEAM: u8 = 17;
const TONGUE: u8 = 19;
const HEADS: [u8; 3] = [16, 17, 18];

impl State {
    /// Points the beam of a guardian or the tongue of a frog at whom `aims` names, and each
    /// head of the Wither at whom `heads` names. A target that is not there is none.
    pub(super) fn point_at(&mut self, id: EntityId, aims: MobTarget, heads: [MobTarget; 3]) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        match e.kind.info().map(|k| k.name) {
            Some("guardian" | "elder_guardian") => {
                self.point(id, BEAM, MetadataValue::Beam, aims);
            }
            Some("frog") => self.point(id, TONGUE, MetadataValue::Tongue, aims),
            Some("wither") => {
                for (index, target) in HEADS.into_iter().zip(heads) {
                    self.point(id, index, MetadataValue::Beam, target);
                }
            }
            _ => {}
        }
    }

    /// Writes whom `target` names into the data at `index` of the mob.
    fn point(
        &mut self,
        id: EntityId,
        index: u8,
        value: fn(Option<Hooked>) -> MetadataValue,
        target: MobTarget,
    ) {
        let named = match target {
            MobTarget::Keep => return,
            MobTarget::Nobody => None,
            MobTarget::Entity(named) => self.named_target(named),
        };
        let at = named.map(|t| self.uuid_of(t).map_or(Hooked::Object(t.0), Hooked::Player));
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let data = (index, value(at));
        if !e.metadata.contains(&data) {
            e.describe(vec![data]);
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
                if looks.contains_key("color") {
                    e.parent_colors = None;
                }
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
