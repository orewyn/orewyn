//! Who killed, as it was at the time of the hit: what plugins watch waits for a tick, and a
//! creeper is gone by then.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

#[derive(Debug, Clone)]
pub(crate) struct Slayer {
    pub id: EntityId,
    /// `None` when it was gone before the hit, so that no message can name it.
    pub name: Option<String>,
    /// The type of a mob. An entity that is not living counts as nobody.
    pub mob: Option<&'static str>,
}

impl State {
    pub(crate) fn slayer(&self, id: Option<EntityId>) -> Option<Slayer> {
        let id = id?;
        let there = self.members.contains_key(&id) || self.entities.all.get(&id).is_some();
        let living = Some(id).filter(|&id| self.is_living(id));
        let mob = living.and_then(|id| self.entities.all.get(&id)?.kind.info());
        Some(Slayer {
            id,
            name: there.then(|| {
                let nick = self.tracking.profiles.nickname(id).map(str::to_owned);
                nick.unwrap_or_else(|| self.entity_name(id))
            }),
            mob: mob.map(|mob| mob.name),
        })
    }
}
