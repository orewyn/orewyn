//! The commands of tracking: what the client is told about others.

use crate::model::PlayerCommand;
use crate::protocol::{Uuid, marker};

use super::Control;
use crate::edge::states::others::Viewer;
use crate::edge::{context::EdgeContext, error::EdgeError, io::Io};

impl Control {
    /// Runs a command about others; another command does nothing.
    pub(super) async fn tracked(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::Others(changes) => {
                let viewer = Viewer {
                    uuid: player,
                    entity_id: self.entity_id,
                    board: &mut self.board,
                };
                self.others.apply(io, ctx, changes, viewer).await
            }
            PlayerCommand::Outline(id, outline) => {
                let board = &mut self.board;
                self.others.outline(io, ctx, board, id, outline).await
            }
            PlayerCommand::Disguise(id, disguise) => {
                self.others.disguise(id, disguise);
                Ok(())
            }
            PlayerCommand::Vanished(vanished) => {
                ctx.roster.set_vanished(player, vanished);
                Ok(())
            }
            PlayerCommand::Nickname(nickname) => {
                ctx.roster.set_nickname(player, nickname);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}
