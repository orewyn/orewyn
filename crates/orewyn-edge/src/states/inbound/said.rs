//! Chat and commands that passed the screen: what of them the kernel gets.

use crate::model::{ClientAction, ClientInfo};
use crate::net::auth::chat::Signature;
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::SystemChat;
use crate::protocol::{Nbt, NbtCompound, TextComponent, marker};

use super::acted;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::control::Control;
use crate::edge::states::proxy_commands;

/// A packet of chat or of a command, with what its client saw before it.
pub(super) struct Said<'a> {
    pub(super) packet: &'a Serverbound,
    pub(super) last_seen: Vec<Signature>,
}

impl Said<'_> {
    /// Gives the kernel `action`, with the signed message of the packet, or
    /// tells the player why it goes nowhere.
    pub(super) async fn act(
        self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        (profile, info): (&Profile, &ClientInfo),
        control: &mut Control,
        action: ClientAction,
    ) -> Result<(), EdgeError> {
        if proxy_commands::take(io, ctx, profile.id, &action).await? {
            return Ok(());
        }
        let checked = match (self.packet, action) {
            (Serverbound::Chat(chat), _) => control
                .relay
                .say(ctx, (profile, info), chat, &self.last_seen)
                .map(ClientAction::Chat),
            (packet, ClientAction::Command(mut typed)) => {
                let signed = match packet {
                    Serverbound::ChatCommandSigned(c) => Some(c),
                    _ => None,
                };
                control
                    .relay
                    .command(ctx, &typed.line, signed, &self.last_seen)
                    .map(|said| {
                        typed.said = said;
                        ClientAction::Command(typed)
                    })
            }
            (_, action) => Ok(action),
        };
        match checked {
            Ok(action) => {
                acted(ctx, profile, action);
                Ok(())
            }
            Err(key) => refuse(io, key).await,
        }
    }
}

/// Tells the player why their message went nowhere.
async fn refuse(io: &mut Io<marker::Play>, key: &str) -> Result<(), EdgeError> {
    let reason = NbtCompound::default()
        .with("translate", Nbt::String(key.to_owned()))
        .with("color", Nbt::String("red".to_owned()));
    let content = TextComponent::from_nbt(Nbt::Compound(reason))
        .map_err(|e| EdgeError::Setup(e.to_string()))?;
    io.send(&SystemChat {
        content,
        overlay: false,
    })
    .await
}
