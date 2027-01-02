//! What `host:entities/write.remove-restored` takes away: every entity that carries the
//! mark of one placement, without drops.

use orewyn_shared::world::{ChunkPos, SavedEntity};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Vehicle;

impl State {
    /// Takes away the entities of a world that carry `mark`, in the running world and in
    /// what its loaded chunks hold themselves.
    pub(crate) fn remove_restored(&mut self, world: &str, mark: &str) {
        let Some(format) = self.container_format(world) else {
            return;
        };
        let marked = |nbt: &[u8]| !nbt.is_empty() && format.marked(nbt, mark);
        let running: Vec<EntityId> = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| e.world() == world && e.kept.as_ref().is_some_and(|k| marked(&k.nbt)))
            .map(|(&id, _)| id)
            .collect();
        for id in running {
            self.forget_leash(id);
            self.remove_entity(id);
        }
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let placed: Vec<(ChunkPos, [u8; 16])> = chunks
            .placed_chunks()
            .flat_map(|c| {
                let at = c.pos;
                let all = c.placed.clone().unwrap_or_default().into_iter();
                all.filter(|p| marked(&p.nbt)).map(move |p| (at, p.uuid))
            })
            .collect();
        for (pos, uuid) in placed {
            chunks.remove_placed(pos, uuid);
        }
        let other = |one: &SavedEntity| !marked(&one.nbt);
        let populated: Vec<ChunkPos> = chunks.populated().collect();
        for pos in populated {
            chunks.retain_dormant(pos, other);
        }
        let mut emptied = chunks.carts.take_where(|c| marked(c.nbt()));
        emptied.extend(chunks.boats.take_where(|b| marked(b.nbt())));
        emptied.extend(chunks.falls.take_where(marked));
        for pos in emptied {
            chunks.touch(pos);
        }
    }
}
