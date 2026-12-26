//! The resource packs that plugins sent to this client
//! ([ADR-0341](../../../../docs/adr/ADR-0341-plugin-resource-packs.md)). The edge
//! takes a status only of a pack that it sent.

use std::collections::BTreeMap;

use uuid::Uuid;

use crate::model::{PackAnswer, PackCommand, PackOffer, PackState};
use crate::net::auth::name_uuid;
use crate::protocol::generated::play::clientbound::{ResourcePackPop, ResourcePackPush};
use crate::protocol::generated::play::serverbound::ResourcePack;
use crate::protocol::generated::types::ResourcePackAction;
use crate::protocol::{BoundedString, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::component;

/// One pack that the client was told about.
#[derive(Debug)]
struct Sent {
    plugin: String,
    number: u8,
    required: bool,
    /// Taken away: forgotten once the client says so.
    popped: bool,
}

/// The packs of plugins, by the UUID that the client knows. A plugin has at
/// most [`crate::model::PACKS_PER_PLUGIN`] numbers, which bounds the map.
#[derive(Debug, Default)]
pub(crate) struct PluginPacks(BTreeMap<Uuid, Sent>);

/// A UUID that two plugins cannot share.
fn id(plugin: &str, number: u8) -> Uuid {
    name_uuid(&format!("orewyn:pack:{plugin}/{number}"))
}

impl PluginPacks {
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        command: PackCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PackCommand::Push { plugin, offer } => self.push(io, plugin, *offer).await,
            PackCommand::Pop { plugin, number } => {
                let id = id(&plugin, number);
                if let Some(sent) = self.0.get_mut(&id) {
                    sent.popped = true;
                }
                io.send(&ResourcePackPop { id: Some(id) }).await
            }
        }
    }

    async fn push(
        &mut self,
        io: &mut Io<marker::Play>,
        plugin: String,
        offer: PackOffer,
    ) -> Result<(), EdgeError> {
        let id = id(&plugin, offer.number);
        let refused = |_| EdgeError::Setup("the resource pack of a plugin".into());
        io.send(&ResourcePackPush {
            id,
            url: BoundedString::new(offer.url).map_err(refused)?,
            hash: BoundedString::new(offer.sha1).map_err(refused)?,
            required: offer.required,
            prompt: offer.prompt.as_ref().map(component).transpose()?,
        })
        .await?;
        let sent = Sent {
            plugin,
            number: offer.number,
            required: offer.required,
            popped: false,
        };
        self.0.insert(id, sent);
        Ok(())
    }

    /// The status in a packet, if it is of a pack that was sent, and whether
    /// the player declined one that they need.
    pub(crate) fn answered(&mut self, packet: &ResourcePack) -> Option<(PackAnswer, bool)> {
        let sent = self.0.get(&packet.id)?;
        let state = state(packet.action);
        let answer = PackAnswer {
            plugin: sent.plugin.clone(),
            number: sent.number,
            state,
        };
        let refused = sent.required && !sent.popped && state == PackState::Declined;
        if sent.popped && state == PackState::Discarded {
            self.0.remove(&packet.id);
        }
        Some((answer, refused))
    }

    /// Takes every pack of a plugin off a client that leaves this instance.
    pub(crate) async fn leave(&mut self, io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
        for (id, sent) in std::mem::take(&mut self.0) {
            if !sent.popped {
                io.send(&ResourcePackPop { id: Some(id) }).await?;
            }
        }
        Ok(())
    }
}

const fn state(action: ResourcePackAction) -> PackState {
    match action {
        ResourcePackAction::SuccessfullyLoaded => PackState::Loaded,
        ResourcePackAction::Declined => PackState::Declined,
        ResourcePackAction::FailedDownload => PackState::FailedDownload,
        ResourcePackAction::Accepted => PackState::Accepted,
        ResourcePackAction::Downloaded => PackState::Downloaded,
        ResourcePackAction::InvalidUrl => PackState::InvalidUrl,
        ResourcePackAction::FailedReload => PackState::FailedReload,
        ResourcePackAction::Discarded => PackState::Discarded,
    }
}
