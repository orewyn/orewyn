//! The senses of one mob of a batch, as its mind reads them.

use super::{MobBatch, MobSense};
use crate::world::mobs::MobSenses;

impl MobBatch {
    /// The senses of `mob`, which is one of this batch.
    #[must_use]
    pub fn senses<'a>(&'a self, mob: &'a MobSense) -> MobSenses<'a> {
        MobSenses {
            feet: mob.feet,
            velocity: mob.velocity,
            yaw: mob.yaw,
            size: mob.size,
            on_ground: mob.on_ground,
            players: &self.players,
            id: mob.id,
            baby: mob.baby,
            in_love: mob.in_love,
            peers: self
                .peers
                .iter()
                .find(|(kind, _)| *kind == mob.kind)
                .map_or(&[], |(_, peers)| peers.as_slice()),
            leash: mob.leash,
            hurt: mob.hurt,
            attacked: mob.attacked,
            curled: mob.curled,
            pushed: mob.pushed,
            undead: &self.undead,
            sitting: mob.sitting,
            owner: mob.owner,
            threat: mob.threat,
            target: mob.target,
            sees_target: mob.sees_target,
            ignited: mob.ignited,
            feared: &self.feared,
            forage: mob.forage,
            breaks_doors: mob.breaks_doors,
            near: &mob.near,
            hurt_by: mob.hurt_by,
            items: &mob.items,
            held: mob.held.as_ref(),
            clicked: mob.clicked.as_ref(),
            riders: &mob.riders,
            tamed: mob.tamed,
            attributes: mob.attributes,
            parents: mob.parents,
            variant: mob.variant.as_deref(),
            color: mob.color.as_deref(),
            sheared: mob.sheared,
            parent_colors: (mob.parent_colors.as_ref()).map(|[a, b]| [a.as_str(), b.as_str()]),
            resting: mob.resting,
            note: mob.note,
            jukebox: mob.jukebox,
        }
    }
}
