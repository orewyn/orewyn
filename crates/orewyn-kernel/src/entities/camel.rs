//! What a camel's client reads of it: whether it sits or stands and since when, and that it
//! dashes. The provider of its mobs says when it sits, by the `sitting` of its looks
//! ([ADR-2874](../../../../docs/adr/ADR-2874-a-camel-sits-by-its-looks-and-dashes-by-its-mount.md)).
//!
//! `ponytail:` a sitting baby is half a sitting adult, not the 0.425 high of `Camel` of 26.4.1.
//! Upgrade path: the sizes of babies, with the report of the sizes.

use orewyn_shared::world::mobs::MobLooks;
use orewyn_shared::world::tag::{Compound, Tag};

use super::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Metadata, MetadataValue, Pose};

/// The index of the pose in the data of every entity.
const POSE: u8 = 6;
/// The index of a camel's dash flag in its data.
const DASH: u8 = 19;
/// The index of the time of a camel's last change of pose, which is negative while it sits.
const POSE_TICK: u8 = 20;
/// How far a sitting camel's rider may move it without it being a walk.
const SHIFT: f64 = 0.01;
/// The height of a sitting camel and of its eyes, as `Camel` of 26.4.1.
const SITTING: (f32, f32) = (0.945, 0.845);

/// Whether the mob is a camel of either kind.
fn is_camel(e: &Entity) -> bool {
    e.kind
        .info()
        .is_some_and(|k| matches!(k.name, "camel" | "camel_husk"))
}

/// Whether the mob is a camel that sits or sits down.
pub(crate) fn sits(e: &Entity) -> bool {
    let since = |(index, value): &Metadata| {
        *index == POSE_TICK && matches!(value, MetadataValue::Long(t) if *t < 0)
    };
    is_camel(e) && e.metadata.iter().any(since)
}

/// The height and eye height of a grown camel that sits, which is `None` for one that stands
/// and for any other entity.
pub(super) fn sitting_size(e: &Entity) -> Option<(f32, f32)> {
    sits(e).then_some(SITTING)
}

/// Whether the camel's box follows its data at `index`.
pub(super) fn sizes_body(e: &Entity, index: u8) -> bool {
    index == POSE_TICK && is_camel(e)
}

/// Whether the move to `to` is one that a sitting camel cannot make.
pub(crate) fn gets_nowhere(e: &Entity, to: [f64; 3]) -> bool {
    sits(e) && (to[0] - e.position[0]).hypot(to[2] - e.position[2]) > SHIFT
}

/// Whether the value of the mob's data at `index` lasts for a moment, and is not saved.
pub(crate) fn is_passing(e: &Entity, index: u8) -> bool {
    index == DASH && is_camel(e)
}

/// Whether the mob shows that it dashes.
pub(crate) fn shows_dash(e: &Entity) -> bool {
    let on = |(index, value): &Metadata| *index == DASH && *value == MetadataValue::Bool(true);
    e.metadata.iter().any(on)
}

/// What a camel's data says when it dashes, or stops.
pub(crate) fn dash_flag(on: bool) -> Vec<Metadata> {
    vec![(DASH, MetadataValue::Bool(on))]
}

impl State {
    /// Sits a camel down or gets it up, if `looks` says so, and returns the rest of them.
    pub(crate) fn sit_or_stand(&mut self, id: EntityId, looks: &MobLooks) -> Compound {
        let mut rest = looks.values().clone();
        let Some(e) = self.entities.all.get(&id).filter(|e| is_camel(e)) else {
            return rest;
        };
        let Some(&Tag::Byte(sit)) = rest.get("sitting") else {
            return rest;
        };
        rest.remove("sitting");
        let (world, sat) = (e.world().clone(), sits(e));
        if sat == (sit != 0) {
            return rest;
        }
        let now = i64::try_from(self.time_of(&world).game).unwrap_or(i64::MAX);
        // 0 would not tell a sitting camel from a standing one.
        let now = now.max(1);
        let (pose, since) = if sit == 0 {
            (Pose::Standing, now)
        } else {
            (Pose::Sitting, -now)
        };
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.describe(vec![
                (POSE, MetadataValue::Pose(pose)),
                (POSE_TICK, MetadataValue::Long(since)),
            ]);
        }
        rest
    }
}
