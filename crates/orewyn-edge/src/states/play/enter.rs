//! How a client gets into play: it joins a world, or stayed in one.

use std::time::Instant;

use crate::model::{BlockPlace, ConnectionInfo};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::clientbound::PlayerInfoUpdate;
use crate::protocol::generated::types::{GameType, PlayerInfoAdd, PlayerInfoEntry};
use crate::protocol::{Masked, MaskedVec, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;
use crate::edge::states::handover::Handover;
use crate::edge::states::world;

/// The control that play starts with, and the keep-alive that the client has
/// yet to answer.
pub(super) async fn begin(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    connection: &ConnectionInfo,
    (handover, last_death, entity_id): (Option<Box<Handover>>, Option<BlockPlace>, i32),
) -> Result<(Control, Option<(i64, Instant)>), EdgeError> {
    let Some(from) = handover else {
        let mut control = Control::new(entity_id);
        control.last_death = last_death;
        enter(io, ctx, profile, &mut control).await?;
        return Ok((control, None));
    };
    let who = (profile.id, connection.operator);
    let pending = from.pending;
    Ok((from.arrive(io, ctx, who, last_death).await?, pending))
}

/// Shows the client its world and itself.
async fn enter(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    control: &mut Control,
) -> Result<(), EdgeError> {
    let Some(first) = ctx.settings.worlds.default_world() else {
        return Err(EdgeError::Setup(
            "the default world is not configured".into(),
        ));
    };
    let world = &ctx.settings.spawns.apply(first);
    let died = control.last_death.as_ref();
    world::join(io, ctx, control.entity_id, world, died).await?;
    show_in_tab_list(io, profile).await?;
    control.others.listed_self(profile.id, profile.name.clone());
    control.place.enter(ctx, &world.id);
    world::arrive(io, world, &mut control.teleports).await
}

/// Adds the player to its own tab list as a listed spectator. The client
/// reads its game mode from this entry; without it, the client is no
/// spectator and waits up to 30 seconds for the chunk under it. It must
/// come before `level_chunks_load_start`.
async fn show_in_tab_list(io: &mut Io<marker::Play>, profile: &Profile) -> Result<(), EdgeError> {
    let wire = crate::edge::states::login::wire_profile(profile);
    let entry = PlayerInfoEntry {
        profile_id: wire.id,
        add_player: Some(PlayerInfoAdd {
            name: wire.name,
            properties: wire.properties,
        }),
        chat_session: None,
        game_mode: Some(GameType::Spectator),
        listed: Some(true),
        latency: None,
        display_name: None,
        list_order: None,
        show_hat: None,
    };
    let entries = MaskedVec::new(entry.mask(), vec![entry])
        .ok_or_else(|| EdgeError::Setup("tab list entry".into()))?;
    io.send(&PlayerInfoUpdate { entries }).await
}
