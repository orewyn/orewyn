//! What is on the client's screen: the inventory screens and menus, and what goes as it leaves.

use uuid::Uuid;

use super::Control;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::menu::closed;
use crate::edge::states::{display, window, world};
use crate::model::{Acted, ClientAction, PlayerCommand};
use crate::protocol::marker;

impl Control {
    /// The commands of the inventory screens and menus.
    pub(super) async fn screen(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        player: Uuid,
        command: PlayerCommand,
    ) -> Result<(), EdgeError> {
        match command {
            PlayerCommand::Window(w) => {
                if w.menu.is_some()
                    && let Some(menu) = self.menu.forget()
                {
                    closed(ctx, player, menu);
                }
                self.screens.show(io, &ctx.components, *w).await
            }
            PlayerCommand::CloseWindow(id) => self.screens.close(io, id).await,
            PlayerCommand::HeldSlot(slot) => window::held_slot(io, slot).await,
            PlayerCommand::Experience(e) => window::experience(io, e).await,
            PlayerCommand::OpenMenu(menu) => {
                // The menu takes the place of a container screen.
                if let Some(id) = self.screens.forget()
                    && let Some(a) = Acted::new(player, ClientAction::ContainerClosed(id))
                {
                    ctx.link.acted(a);
                }
                if let Some(old) = self
                    .menu
                    .open(io, &ctx.components, *menu, &self.screens.lower)
                    .await?
                {
                    closed(ctx, player, old);
                }
                Ok(())
            }
            PlayerCommand::CloseMenu(id) => self.menu.close(io, &id).await,
            _ => Ok(()),
        }
    }

    /// Takes what stays on the client's screen when it leaves this instance.
    pub(in crate::edge::states) async fn leave(
        &mut self,
        io: &mut Io<marker::Play>,
    ) -> Result<(), EdgeError> {
        for bar in self.bars.clone() {
            display::show(io, &mut self.bars, &PlayerCommand::RemoveBossBar(bar)).await?;
        }
        display::show(io, &mut self.bars, &PlayerCommand::ClearTitle).await?;
        // The next instance sends only the links that its config has.
        self.clear_links(io).await?;
        let none = crate::model::Text::plain("");
        world::tab_list(io, &none, &none).await
    }
}
