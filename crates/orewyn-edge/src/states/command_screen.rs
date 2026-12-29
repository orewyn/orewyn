//! The screens of a command block and of a command block minecart.

use uuid::Uuid;

use crate::edge::states::control::Control;
use crate::edge::states::position::coords;
use crate::model::{ClientAction, CommandBlockMode, CommandHolder, CommandSet};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::types::CommandBlockMode as WireMode;

impl Control {
    /// The action that a packet reports, if it is from one of these screens. Only a cart
    /// that the client shows has its screen.
    pub(super) fn command_screen(&self, packet: &Serverbound) -> Option<ClientAction> {
        action(packet, |id| {
            let mut shown = self.others.shown.iter();
            shown
                .find(|(_, (client, _))| *client == id)
                .map(|(&target, _)| target)
        })
    }
}

fn action(packet: &Serverbound, cart: impl Fn(i32) -> Option<u64>) -> Option<ClientAction> {
    let (holder, command, track_output) = match packet {
        Serverbound::SetCommandBlock(s) => {
            let holder = CommandHolder::Block {
                pos: coords(s.pos),
                mode: match s.mode {
                    WireMode::Sequence => CommandBlockMode::Chain,
                    WireMode::Auto => CommandBlockMode::Repeating,
                    WireMode::Redstone => CommandBlockMode::Impulse,
                },
                conditional: s.flags.conditional,
                always_active: s.flags.automatic,
            };
            (holder, s.command.as_str(), s.flags.track_output)
        }
        Serverbound::SetCommandMinecart(s) => {
            let holder = CommandHolder::Cart {
                entity: cart(s.entity.0)?,
                uuid: Uuid::nil(),
            };
            (holder, s.command.as_str(), s.track_output)
        }
        _ => return None,
    };
    Some(ClientAction::SetCommand(Box::new(CommandSet {
        holder,
        world: String::new(),
        command: command.to_owned(),
        track_output,
    })))
}
