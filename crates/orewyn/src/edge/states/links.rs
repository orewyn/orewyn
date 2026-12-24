//! What ties one entity a client shows to another: who rides what, and the camera of a
//! spectator ([ADR i0417](../../../../docs/adr/i0417-spectator-camera.md)).

use crate::protocol::generated::play::clientbound::{SetCamera, SetPassengers};
use crate::protocol::{PrefixedVec, Uuid, VarInt, marker};

use super::others::Others;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

impl Others {
    /// Who the client's entity with this ID is.
    pub(crate) fn uuid_of(&self, client: i32) -> Option<Uuid> {
        let found = self.shown.values().find(|(id, _)| *id == client);
        found.map(|&(_, uuid)| uuid)
    }

    pub(super) async fn seat(
        &self,
        io: &mut Io<marker::Play>,
        vehicle: u64,
        riders: &[u64],
    ) -> Result<(), EdgeError> {
        let Some(&(vehicle, _)) = self.shown.get(&vehicle) else {
            return Ok(());
        };
        let known = |id: &u64| self.shown.get(id).map(|&(id, _)| VarInt(id));
        let passengers = PrefixedVec::new(riders.iter().filter_map(known).collect())
            .map_err(|_| EdgeError::Setup("passengers".into()))?;
        io.send(&SetPassengers {
            vehicle: VarInt(vehicle),
            passengers,
        })
        .await
    }

    /// Views through a shown entity, or through the player itself.
    pub(super) async fn camera(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        target: Option<u64>,
    ) -> Result<(), EdgeError> {
        let id = match target {
            Some(target) => self.shown.get(&target).map(|&(id, _)| id),
            None => ctx.roster.get(player).map(|member| member.entity_id),
        };
        if let Some(id) = id {
            io.send(&SetCamera {
                camera_id: VarInt(id),
            })
            .await?;
        }
        Ok(())
    }
}
