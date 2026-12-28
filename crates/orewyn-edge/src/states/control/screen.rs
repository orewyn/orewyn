//! The commands of the inventory screens and menus.

use uuid::Uuid;

use super::Control;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::menu::closed;
use crate::edge::states::window;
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
                    && let Some(menu) = self.menu.taken_over(w.plugin_menu.as_ref())
                {
                    closed(ctx, player, menu);
                }
                let mount = w.mount.and_then(|m| self.others.client_id(m.entity));
                self.screens.show(io, &ctx.components, *w, mount).await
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
            PlayerCommand::TestStatus { test, size } => {
                crate::edge::states::testing::status(io, test.as_ref(), size).await
            }
            PlayerCommand::OpenSignEditor { pos, front } => {
                self.chunks.editor(io, pos, front).await
            }
            PlayerCommand::OpenBook(view) => {
                crate::edge::states::book::open(io, ctx, &mut self.message_clicks, *view).await
            }
            PlayerCommand::ReadBook(hand) => crate::edge::states::book::read(io, hand).await,
            _ => Ok(()),
        }
    }
}
