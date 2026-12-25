//! Showing an NPC: a profile that is not in the tab list, then a player entity
//! ([ADR 0485](../../../../docs/adr/0485-player-npcs.md)).

use crate::model::NpcLook;
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::clientbound::{PlayerInfoRemove, PlayerInfoUpdate};
use crate::protocol::generated::types::{PlayerInfoAdd, PlayerInfoEntry, ProfileProperty};
use crate::protocol::{BoundedString, Masked, MaskedVec, PrefixedVec, Uuid, marker};

use super::board::Board;
use super::others::{Others, Viewer};
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The signed textures of the viewer itself, or of the NPC's skin.
fn textures(look: &NpcLook, viewer: Option<&Profile>) -> Option<ProfileProperty> {
    let own = viewer.filter(|_| look.viewer_skin).and_then(|profile| {
        let textures = profile.properties.iter().find(|p| p.name == "textures")?;
        Some((textures.value.as_str(), textures.signature.as_deref()?))
    });
    let set = look.skin.as_ref();
    let (value, signature) =
        own.or_else(|| set.map(|s| (s.value.as_str(), s.signature.as_str())))?;
    Some(ProfileProperty {
        name: BoundedString::truncated("textures"),
        value: BoundedString::truncated(value),
        signature: Some(BoundedString::truncated(signature)),
    })
}

fn profile(look: &NpcLook, viewer: Option<&Profile>) -> Result<PlayerInfoAdd, EdgeError> {
    let textures = textures(look, viewer).into_iter();
    Ok(PlayerInfoAdd {
        name: BoundedString::truncated(&look.name),
        properties: PrefixedVec::new(textures.collect())
            .map_err(|_| EdgeError::Setup("NPC skin".into()))?,
    })
}

impl Others {
    /// Gives the client the profile of an NPC, which its entity needs.
    pub(super) async fn list_npc(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        uuid: Uuid,
        look: &NpcLook,
        viewer: &mut Viewer<'_>,
    ) -> Result<(), EdgeError> {
        // A client keeps the first profile it got: take an old one away, which a
        // change of world leaves behind.
        self.forget_npc(io, uuid, viewer.board).await?;
        let own = ctx.roster.get(viewer.uuid);
        let entry = PlayerInfoEntry {
            profile_id: uuid,
            listed: Some(false),
            add_player: Some(profile(look, own.as_ref().map(|m| &m.profile))?),
            chat_session: None,
            game_mode: None,
            latency: None,
            display_name: None,
            list_order: None,
            show_hat: None,
        };
        let entries = MaskedVec::new(entry.mask(), vec![entry])
            .ok_or_else(|| EdgeError::Setup("NPC profile".into()))?;
        io.send(&PlayerInfoUpdate { entries }).await?;
        let hidden = (!look.name_shown).then(|| look.name.clone());
        if let Some(name) = &hidden {
            viewer.board.hide_name(io, name, true).await?;
        }
        self.npcs.insert(uuid, hidden);
        Ok(())
    }

    /// Takes every NPC's profile and hidden name off the client, before it forgets
    /// their entities: a client keeps both across a change of level.
    pub(super) async fn forget_npcs(
        &mut self,
        io: &mut Io<marker::Play>,
        board: &mut Board,
    ) -> Result<(), EdgeError> {
        let all: Vec<Uuid> = self.npcs.keys().copied().collect();
        for uuid in all {
            self.forget_npc(io, uuid, board).await?;
        }
        Ok(())
    }

    /// Takes the profile of an NPC off the client; does nothing for a player.
    pub(super) async fn forget_npc(
        &mut self,
        io: &mut Io<marker::Play>,
        uuid: Uuid,
        board: &mut Board,
    ) -> Result<(), EdgeError> {
        if let Some(hidden) = self.npcs.remove(&uuid) {
            // A client hides by name: another NPC with it keeps it hidden.
            if let Some(name) = hidden
                && !self.npcs.values().any(|n| n.as_ref() == Some(&name))
            {
                board.hide_name(io, &name, false).await?;
            }
            let profile_ids = PrefixedVec::new(vec![uuid])
                .map_err(|_| EdgeError::Setup("NPC profile removal".into()))?;
            io.send(&PlayerInfoRemove { profile_ids }).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::NpcSkin;
    use crate::net::auth::session::ProfileProperty as Signed;

    #[test]
    fn the_viewer_skin_replaces_the_set_one_only_for_a_signed_viewer() {
        let mut look = NpcLook {
            name: "Mirror".into(),
            skin: Some(NpcSkin {
                value: "set".into(),
                signature: "s".into(),
            }),
            skin_parts: 0,
            name_shown: true,
            viewer_skin: true,
        };
        let viewer = |signature: Option<&str>| Profile {
            id: Uuid::nil(),
            name: "Ann".into(),
            properties: vec![Signed {
                name: "textures".into(),
                value: "own".into(),
                signature: signature.map(str::to_owned),
            }],
        };
        let skin = |look: &NpcLook, viewer: &Profile| {
            textures(look, Some(viewer)).map(|p| p.value.to_string())
        };
        assert_eq!(skin(&look, &viewer(Some("x"))).as_deref(), Some("own"));
        assert_eq!(skin(&look, &viewer(None)).as_deref(), Some("set"));
        look.viewer_skin = false;
        assert_eq!(skin(&look, &viewer(Some("x"))).as_deref(), Some("set"));
    }
}
