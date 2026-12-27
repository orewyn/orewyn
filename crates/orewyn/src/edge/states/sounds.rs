//! The sounds that plugins play and stop
//! ([ADR-0338](../../../../../docs/adr/ADR-0338-plugin-sounds.md)).

use crate::model::{NamedSound, SoundCategory, SoundFrom};
use crate::protocol::generated::play::clientbound::{Cooldown, Sound, SoundEntity, StopSound};
use crate::protocol::generated::types::{SoundEvent, SoundSource};
use crate::protocol::{IdOr, Identifier, VarInt, marker};

use super::effects::eighths;
use super::others::Others;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

const fn source(category: SoundCategory) -> SoundSource {
    match category {
        SoundCategory::Master => SoundSource::Master,
        SoundCategory::Music => SoundSource::Music,
        SoundCategory::Record => SoundSource::Record,
        SoundCategory::Weather => SoundSource::Weather,
        SoundCategory::Block => SoundSource::Block,
        SoundCategory::Hostile => SoundSource::Hostile,
        SoundCategory::Neutral => SoundSource::Neutral,
        SoundCategory::Player => SoundSource::Player,
        SoundCategory::Ambient => SoundSource::Ambient,
        SoundCategory::Voice => SoundSource::Voice,
        SoundCategory::Ui => SoundSource::Ui,
    }
}

fn identifier(name: &str) -> Result<Identifier, EdgeError> {
    Identifier::new(name).map_err(|e| EdgeError::Setup(e.to_string()))
}

impl Others {
    /// The ID on this client of the player or NPC with `uuid`.
    fn entity_of(&self, ctx: &EdgeContext, uuid: uuid::Uuid) -> Option<i32> {
        // A player's own entity is never among the shown ones.
        let member = ctx.roster.get(uuid).map(|m| m.entity_id);
        member.or_else(|| {
            let mut shown = self.shown.values();
            shown.find(|(_, u)| *u == uuid).map(|&(id, _)| id)
        })
    }
}

/// Plays a sound. One from an entity that the client does not show plays nothing.
pub(crate) async fn play(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    others: &Others,
    from: SoundFrom,
    sound: NamedSound,
) -> Result<(), EdgeError> {
    // Vanilla sends a sound of `/playsound` by name, so that a resource pack can add one.
    let event = IdOr::Inline(SoundEvent {
        location: identifier(&sound.name)?,
        fixed_range: None,
    });
    let NamedSound {
        category,
        volume,
        pitch,
        seed,
        ..
    } = sound;
    match from {
        SoundFrom::Place(at) => {
            let [x, y, z] = at.map(eighths);
            io.send(&Sound {
                sound: event,
                source: source(category),
                x,
                y,
                z,
                volume,
                pitch,
                seed,
            })
            .await
        }
        SoundFrom::Entity(uuid) => {
            let Some(entity) = others.entity_of(ctx, uuid) else {
                return Ok(());
            };
            io.send(&SoundEntity {
                sound: event,
                source: source(category),
                entity: VarInt(entity),
                volume,
                pitch,
                seed,
            })
            .await
        }
    }
}

pub(crate) async fn stop(
    io: &mut Io<marker::Play>,
    name: Option<String>,
    category: Option<SoundCategory>,
) -> Result<(), EdgeError> {
    let name = name.as_deref().map(identifier).transpose()?;
    io.send(&StopSound {
        source: category.map(source),
        name,
    })
    .await
}

/// The cooldown of an item, which the client draws over it.
pub(crate) async fn cooldown(
    io: &mut Io<marker::Play>,
    group: &str,
    ticks: u32,
) -> Result<(), EdgeError> {
    io.send(&Cooldown {
        cooldown_group: identifier(group)?,
        duration: VarInt(i32::try_from(ticks).unwrap_or(i32::MAX)),
    })
    .await
}
