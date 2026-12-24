//! What a client loses when it moves to another instance.

use crate::model::PlayerCommand;
use crate::protocol::marker;

use super::Control;
use crate::edge::states::{display, world};
use crate::edge::{error::EdgeError, io::Io};

impl Control {
    /// Takes what stays on the client's screen when it leaves this instance.
    pub(in crate::edge::states) async fn leave(
        &mut self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        for bar in self.bars.clone() {
            display::show(io, &mut self.bars, &PlayerCommand::RemoveBossBar(bar)).await?;
        }
        display::show(io, &mut self.bars, &PlayerCommand::ClearTitle).await?;
        self.chunks.fakes.clear();
        self.others.end_outlines(io, &mut self.board).await?;
        // The next instance sends only the links that its config has.
        self.clear_links(io).await?;
        let none = crate::model::Text::plain("");
        world::tab_list(io, &none, &none).await
    }
}
