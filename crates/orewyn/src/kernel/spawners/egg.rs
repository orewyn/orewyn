//! A spawn egg used on a spawner, which names what it spawns.

use orewyn_shared::world::game_rules::SPAWNER_BLOCKS_WORK;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Hand, Message, PlayerCommand, UseOnBlock};

impl State {
    /// Gives the clicked spawner the mob of the held spawn egg. Returns `false` where the
    /// item is no egg or the block no spawner.
    ///
    /// `ponytail:` only the type of the egg counts, not the entity data that an operator's
    /// egg may carry. Upgrade path: its `entity_data` component as the spawn data.
    pub(crate) fn egg_on_spawner(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: &ItemStack,
        creative: bool,
    ) -> Result<bool, String> {
        let Some(kind) = held.kind.name.strip_suffix("_spawn_egg") else {
            return Ok(false);
        };
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let world = world.clone();
        if self.spawner_at(&world, used.block).is_none() {
            return Ok(false);
        }
        if !self.rules_of(&world).bool(SPAWNER_BLOCKS_WORK) {
            let message = Message::key("advMode.notEnabled.spawner");
            let command = PlayerCommand::SystemMessage {
                message,
                overlay: false,
            };
            self.send_command(player, command);
            return Err("spawners do not work in this world".to_owned());
        }
        let format = self.inventories.data.format.clone();
        let chunks = self
            .chunks
            .get_mut(&world)
            .ok_or("this world has no blocks")?;
        let (format, old) = format
            .zip(chunks.block_entity(used.block))
            .ok_or("the spawner holds nothing")?;
        let new = format.with_spawner_mob(old, kind);
        chunks.set_block_entity(used.block, new);
        self.block_entity_written(&world, used.block);
        self.swing(player, Hand::Main);
        if !creative {
            self.inventory(player).use_one(hotbar);
            self.show_window(player);
        }
        Ok(true)
    }
}
