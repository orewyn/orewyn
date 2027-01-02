//! The players that this client is shown as something else
//! ([ADR-3725](../../../../../docs/adr/ADR-3725-plugins-show-a-player-as-another-entity.md)).
//!
//! The kernel tracks them as the players that they are: what differs is put into the packets
//! here. An entity of another kind has its own meaning for an index of entity data, and a
//! client ends the connection for an arm, equipment or attributes of what is not living.

use std::sync::Arc;

use crate::model::{Disguise, EntitySpawn, EntityUpdate, Metadata, MetadataValue, Stance};
use crate::protocol::{Uuid, marker};

use super::Others;
use crate::edge::states::entity::{Added, spawn_frames, update_frames};
use crate::edge::states::status_effects::send_scale;
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

/// The index of the shared flags and of the pose, in the data of every entity.
const FLAGS: u8 = 0;
const POSE: u8 = 6;
/// The last index that every entity has, and the last that every living entity has.
const ENTITY_DATA: u8 = 7;
const LIVING_DATA: u8 = 14;

/// The values of a player as the disguise takes them: those that the kind has and does not
/// fix, with the flags of both.
fn of_player(disguise: &Disguise, values: &[Metadata]) -> Vec<Metadata> {
    let form = &disguise.form;
    let last = match form.kind {
        None => u8::MAX,
        Some(_) if disguise.living => LIVING_DATA,
        Some(_) => ENTITY_DATA,
    };
    let fixed = |index: u8| {
        (index == POSE && form.pose.is_some()) || form.metadata.iter().any(|(i, _)| *i == index)
    };
    let mut kept = Vec::new();
    for (index, value) in values.iter().filter(|(index, _)| *index <= last) {
        match (
            *index,
            value,
            form.metadata.iter().find(|(i, _)| *i == FLAGS),
        ) {
            (FLAGS, MetadataValue::Byte(own), Some((_, MetadataValue::Byte(set)))) => {
                kept.push((FLAGS, MetadataValue::Byte(own | set)));
            }
            _ if !fixed(*index) => kept.push((*index, value.clone())),
            _ => {}
        }
    }
    kept
}

/// All the data of the disguise when it appears.
fn at_spawn(disguise: &Disguise, stance: Stance) -> Vec<Metadata> {
    let mut values = of_player(disguise, &stance.metadata());
    let form = &disguise.form;
    let pose = form.pose.map(|p| (POSE, MetadataValue::Pose(p)));
    for (index, value) in form.metadata.iter().cloned().chain(pose) {
        if !values.iter().any(|(i, _)| *i == index) {
            values.push((index, value));
        }
    }
    values
}

impl Others {
    /// Shows the player with the kernel ID `id` as something else the next time that it
    /// appears, which the kernel sees to, or as itself.
    pub(crate) fn disguise(&mut self, id: u64, disguise: Option<Arc<Disguise>>) {
        match disguise {
            Some(disguise) => self.disguises.insert(id, disguise),
            None => self.disguises.remove(&id),
        };
    }

    /// Whether the client has `id` as an entity that has no arm to swing and wears nothing.
    pub(super) fn is_lifeless(&self, id: u64) -> bool {
        self.disguises.get(&id).is_some_and(|d| !d.living)
    }

    /// [`Self::is_lifeless`], of the player with `uuid`.
    pub(super) fn is_lifeless_player(&self, uuid: Uuid) -> bool {
        let mut shown = self.shown.iter();
        shown.any(|(&id, &(_, of))| of == uuid && self.is_lifeless(id))
    }

    /// Adds the disguise in place of the player, and returns the data that it was given.
    pub(super) async fn spawn_disguised(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        mut added: Added,
        (spawn, stance): (&EntitySpawn, Stance),
        skin_parts: u8,
    ) -> Result<Option<Vec<Metadata>>, EdgeError> {
        let Some(disguise) = self.disguises.get(&spawn.id) else {
            return Ok(None);
        };
        let form = &disguise.form;
        let skin_parts = match form.kind {
            Some(kind) => {
                (added.kind, added.data) = (i32::from(kind), form.data);
                None
            }
            None => Some(skin_parts),
        };
        let (id, values) = (added.id, at_spawn(disguise, stance));
        let frames =
            spawn_frames(ctx, added, skin_parts, values.clone()).map_err(EdgeError::Setup)?;
        io.queue_frame(&frames);
        io.flush().await?;
        if disguise.living && (form.scale - 1.0).abs() > f32::EPSILON {
            send_scale(io, ctx, id, form.scale).await?;
        }
        Ok(Some(values))
    }

    /// The update of a disguised player, for this client alone. Returns the data sent.
    pub(super) fn update_disguised(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        client: i32,
        update: &EntityUpdate,
    ) -> Result<Option<Vec<Metadata>>, EdgeError> {
        let Some(disguise) = self.disguises.get(&update.id) else {
            return Ok(None);
        };
        let seen = EntityUpdate {
            metadata: of_player(disguise, &update.metadata),
            ..update.clone()
        };
        let frames = update_frames(ctx, client, &seen).map_err(EdgeError::Setup)?;
        io.queue_frame(&frames);
        Ok(Some(seen.metadata))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NpcForm;

    #[test]
    fn a_kind_gets_only_the_data_that_it_has() {
        let values: Vec<Metadata> = [0, 6, 8, 14, 19]
            .map(|index| (index, MetadataValue::Byte(2)))
            .into();
        let disguise = |kind, living| Disguise {
            form: NpcForm {
                kind,
                metadata: vec![(FLAGS, MetadataValue::Byte(1))],
                ..NpcForm::default()
            },
            living,
        };
        let indices = |d: &Disguise| {
            let kept = of_player(d, &values);
            kept.iter().map(|(i, _)| *i).collect::<Vec<_>>()
        };
        assert_eq!(indices(&disguise(None, true)), [0, 6, 8, 14, 19]);
        assert_eq!(indices(&disguise(Some(1), true)), [0, 6, 8, 14]);
        assert_eq!(indices(&disguise(Some(1), false)), [0, 6]);
        let flags = of_player(&disguise(Some(1), false), &values).remove(0);
        assert_eq!(flags, (FLAGS, MetadataValue::Byte(3)));
    }
}
