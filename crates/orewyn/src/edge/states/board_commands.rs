//! The sidebar and team commands of the kernel.

use crate::model::PlayerCommand;
use crate::protocol::marker;

use super::board::Board;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

impl Board {
    /// Runs a sidebar or team command; another command does nothing.
    pub(crate) async fn run(
        &mut self,
        io: &mut Io<marker::Play>,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::Sidebar { title, lines } => self.sidebar(io, &title, &lines).await,
            PlayerCommand::ClearSidebar => self.clear_sidebar(io).await,
            PlayerCommand::Team {
                name,
                prefix,
                suffix,
                color,
                members,
            } => {
                self.team(io, &name, [&prefix, &suffix], &color, &members)
                    .await
            }
            PlayerCommand::RemoveTeam(name) => self.remove_team(io, &name).await,
            _ => Ok(()),
        }
    }
}
