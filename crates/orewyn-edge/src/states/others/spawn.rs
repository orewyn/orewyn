//! An entity that comes into view.

use std::sync::Arc;

use crate::model::{EntityLook, EntitySpawn};
use crate::protocol::marker;

use super::{Others, Viewer};
use crate::edge::states::entity::{Added, object_id, spawn_frames};
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

impl Others {
    /// Every client gets the same packets, built once, but for an NPC, whose skin may be the
    /// viewer's own.
    pub(super) async fn spawn(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        spawn: &Arc<EntitySpawn>,
        viewer: &mut Viewer<'_>,
    ) -> Result<(), EdgeError> {
        let mut added = Added {
            id: object_id(spawn.id),
            uuid: spawn.uuid,
            kind: 0,
            data: 0,
            position: spawn.position,
            velocity: spawn.velocity,
            angles: [spawn.yaw, spawn.pitch, spawn.head_yaw],
        };
        let (values, skin_parts) = match &spawn.look {
            EntityLook::Player(stance) => {
                // A player that left again has no profile to show.
                let Some(member) = ctx.roster.get(spawn.uuid) else {
                    return Ok(());
                };
                added.id = member.entity_id;
                let (id, parts) = (member.entity_id, member.skin_parts);
                let disguised = self
                    .spawn_disguised(io, ctx, added.clone(), (spawn, *stance), parts)
                    .await?;
                if let Some(values) = disguised {
                    return self.showing(io, ctx, spawn, id, &values).await;
                }
                (stance.metadata(), Some(parts))
            }
            EntityLook::Npc(look, stance) => {
                let values = look.metadata(stance.sneaking);
                let id = added.id;
                self.add_npc(io, ctx, added, look, &values, viewer).await?;
                return self.showing(io, ctx, spawn, id, &values).await;
            }
            EntityLook::Owned {
                kind,
                owner,
                metadata,
            } => {
                // The client drops a bobber whose owner it does not know.
                let Some(member) = ctx.roster.get(*owner) else {
                    return Ok(());
                };
                (added.kind, added.data) = (i32::from(*kind), member.entity_id);
                (metadata.clone(), None)
            }
            EntityLook::Object {
                kind,
                data,
                metadata,
            } => {
                (added.kind, added.data) = (i32::from(*kind), *data);
                (metadata.clone(), None)
            }
        };
        let id = added.id;
        let frames = ctx
            .spawns
            .frame(spawn, || {
                spawn_frames(ctx, added, skin_parts, values.clone())
            })
            .map_err(EdgeError::Setup)?;
        io.queue_frame(&frames);
        io.flush().await?;
        self.showing(io, ctx, spawn, id, &values).await
    }

    /// Notes that the client shows the entity, and outlines it if it should.
    async fn showing(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        spawn: &EntitySpawn,
        id: i32,
        values: &[crate::model::Metadata],
    ) -> Result<(), EdgeError> {
        self.shown.insert(spawn.id, (id, spawn.uuid));
        self.outline_spawned(io, ctx, spawn.id, values).await
    }
}
