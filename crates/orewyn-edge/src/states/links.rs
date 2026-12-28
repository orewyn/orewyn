//! What ties one entity a client shows to another: who rides what, and the camera of a
//! spectator ([ADR-0323](../../../../docs/adr/ADR-0323-spectator-camera.md)).

use crate::model::LeashHolder;
use crate::protocol::generated::play::clientbound::{SetCamera, SetEntityLink, SetPassengers};
use crate::protocol::{PrefixedVec, Uuid, VarInt, marker};

use super::others::Others;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

impl Others {
    /// The entity ID on the client of a shown entity, by kernel ID.
    pub(super) fn client_id(&self, entity: u64) -> Option<i32> {
        self.shown.get(&entity).map(|&(id, _)| id)
    }

    /// Who the client's entity with this ID is.
    pub(crate) fn uuid_of(&self, client: i32) -> Option<Uuid> {
        let found = self.shown.values().find(|(id, _)| *id == client);
        found.map(|&(_, uuid)| uuid)
    }

    pub(super) async fn seat(
        &self,
        io: &mut Io<marker::Play>,
        vehicle: u64,
        riders: &[Option<u64>],
        own: i32,
    ) -> Result<(), EdgeError> {
        let Some(&(vehicle, _)) = self.shown.get(&vehicle) else {
            return Ok(());
        };
        let known = |rider: &Option<u64>| match rider {
            Some(id) => self.shown.get(id).map(|&(id, _)| VarInt(id)),
            None => Some(VarInt(own)),
        };
        let passengers = PrefixedVec::new(riders.iter().filter_map(known).collect())
            .map_err(|_| EdgeError::Setup("passengers".into()))?;
        io.send(&SetPassengers {
            vehicle: VarInt(vehicle),
            passengers,
        })
        .await
    }

    /// Draws the leash of a shown entity to its holder, or takes it off.
    pub(super) async fn leash(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        entity: u64,
        holder: Option<LeashHolder>,
    ) -> Result<(), EdgeError> {
        let Some(&(source, _)) = self.shown.get(&entity) else {
            return Ok(());
        };
        let dest = match holder {
            Some(LeashHolder::Player(uuid)) => ctx.roster.get(uuid).map(|m| m.entity_id),
            Some(LeashHolder::Knot(knot)) => self.shown.get(&knot).map(|&(id, _)| id),
            None => Some(0),
        };
        if let Some(dest) = dest {
            io.send(&SetEntityLink { source, dest }).await?;
        }
        Ok(())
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
