//! The screens of command blocks and command block minecarts. A plugin runs them
//! ([ADR-1363](../../../../docs/adr/ADR-1363-plugins-run-command-blocks.md)): the kernel
//! shows an operator what a block holds and tells plugins what was set on it.

use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::Pos;

use crate::kernel::store::EntityId;
use crate::kernel::testing::translated;
use crate::kernel::tick::State;
use crate::model::{BlockScreen, ClientAction, CommandHolder, CommandSet, PlayerCommand};

/// The three kinds of command block.
pub(crate) const COMMAND_BLOCKS: [&str; 3] = [
    "minecraft:command_block",
    "minecraft:chain_command_block",
    "minecraft:repeating_command_block",
];

/// The event of a command that was set.
const SET: &str = "orewyn:player/set-command";

impl State {
    /// A click on a command block by who may use its screen: the client opens it, and waits
    /// for what the block holds. Returns whether the click was that. While no plugin
    /// watches, the screen gets nothing and nothing can be set.
    pub(super) fn click_command_block(&mut self, player: EntityId, pos: Pos) -> bool {
        let Some((world, _)) = self.command_block_editor(player, pos) else {
            return false;
        };
        if !self.watched(SET) {
            return true;
        }
        let stored = self.chunks.get(&world).and_then(|c| c.block_entity(pos));
        let data = match stored {
            Some(data) => data.to_vec(),
            None => born(),
        };
        let screen = BlockScreen::CommandBlock { pos, data };
        self.send_command(player, PlayerCommand::BlockScreen(screen));
        true
    }

    /// The action as it is, or what a command screen sent with the world and the cart filled
    /// in. `None` ends an action of a player who may not set a command there.
    pub(crate) fn command_set(
        &mut self,
        player: EntityId,
        action: ClientAction,
    ) -> Option<ClientAction> {
        let ClientAction::SetCommand(mut set) = action else {
            return Some(action);
        };
        if !self.may_use_command_screen(player) {
            self.send_command(player, translated("advMode.notAllowed", Vec::new()));
            return None;
        }
        self.fill_holder(player, &mut set)?;
        Some(ClientAction::SetCommand(set))
    }

    fn fill_holder(&mut self, player: EntityId, set: &mut CommandSet) -> Option<()> {
        match &mut set.holder {
            CommandHolder::Block { pos, .. } => {
                set.world = self.command_block_editor(player, *pos)?.0;
            }
            CommandHolder::Cart { entity, uuid } => {
                let (world, number) = self.cart_of(player, *entity)?;
                let cart = self.chunks.get(&world)?.carts.get(number)?;
                (cart.kind == CartKind::Command).then_some(())?;
                *uuid = crate::kernel::minecart::uuid_of(&world, number);
                set.world = world;
            }
        }
        Some(())
    }

    /// The world and the name of the command block at `pos`, if the player may use it.
    fn command_block_editor(
        &mut self,
        player: EntityId,
        pos: Pos,
    ) -> Option<(String, &'static str)> {
        COMMAND_BLOCKS
            .into_iter()
            .find_map(|name| Some((self.game_master_editor(player, pos, name)?, name)))
    }
}

/// The block entity of a command block that has none yet: network NBT with its type.
fn born() -> Vec<u8> {
    let mut data = orewyn_model::wire::NbtCompound::new();
    let kind = "minecraft:command_block".to_owned();
    data.insert("id", orewyn_model::wire::Nbt::String(kind));
    orewyn_model::wire::encode_to_vec(&data)
}
