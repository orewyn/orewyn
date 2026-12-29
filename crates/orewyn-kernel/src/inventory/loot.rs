//! Filling a container from its loot table, the first time that its contents are needed.

use crate::kernel::claims::{Answer, ContainerChoice, Question};
use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::loot::{ContainerLoot, Explore, LootBook};

use orewyn_contracts::{BlockHook, Part};

use super::container::Kind;
use super::explore::Explorer;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;
use crate::model::item::{ContainerData, ContainerFormat, ItemTable};
use crate::model::{Deed, Effect};

impl State {
    /// A block entity with a `LootTable` gets its items and loses the table. On an error it keeps
    /// the table, so nothing is lost. A plugin that claims the block's loot says what fills it.
    /// Gives the table that filled it.
    pub(crate) fn unpack_loot(
        &mut self,
        world: &str,
        pos: Pos,
        kind: Kind,
        opener: Option<EntityId>,
    ) -> Option<String> {
        kind.entity()?;
        let choice = match self.station(world, pos, BlockHook::Loot) {
            Some(owner) => {
                let format = self.inventories.data.format.clone()?;
                let nbt = self.chunks.get(world)?.block_entity(pos)?;
                let (table, seed, _) = format.take_loot(nbt)?;
                Some(self.ask_loot(world, pos, (None, owner), (table, seed), opener)?)
            }
            // The table stays on the block, so that the loot is there when the part is on again.
            None if !self.cfg.parts.on(Part::Loot) => return None,
            None => None,
        };
        self.fill_block(world, pos, kind, choice.as_ref(), opener)
    }

    /// Asks the plugin of the number `owner` what fills the container at `pos`, or the
    /// `vehicle` there, whose own table and seed are `own`.
    pub(super) fn ask_loot(
        &mut self,
        world: &str,
        pos: Pos,
        (vehicle, owner): (Option<&str>, u16),
        (table, seed): (String, i64),
        opener: Option<EntityId>,
    ) -> Option<ContainerChoice> {
        let asked = ContainerChoice {
            table,
            seed,
            luck: opener.map_or(0.0, |player| self.luck_of(player)),
        };
        let question = Question::FillLoot {
            vehicle: vehicle.map(str::to_owned),
            opener: opener.map(|player| self.handles.ensure(player)),
            asked,
        };
        match self.ask_station(world, pos, owner, question)? {
            Answer::Loot(choice) => choice,
            _ => None,
        }
    }

    /// Fills the container at `pos` with `choice`, or with its own table. Gives the table.
    pub(crate) fn fill_block(
        &mut self,
        world: &str,
        pos: Pos,
        kind: Kind,
        choice: Option<&ContainerChoice>,
        opener: Option<EntityId>,
    ) -> Option<String> {
        let (_, size) = kind.entity()?;
        let biome = self.biome_name(world, pos);
        let (Some(format), Some(book), Some(chunks)) = (
            self.inventories.data.format.clone(),
            self.worlds.loot_book(),
            self.chunks.get_mut(world),
        ) else {
            return None;
        };
        let items = &self.inventories.data.table;
        let at = (world, pos, size);
        let explorer = Explorer::new(chunks, self.inventories.maps.as_ref(), pos);
        let explorer = explorer.as_ref().map(Explorer::lend);
        let given = (choice, biome.as_deref(), explorer);
        let (table, data) = unpack_loot(chunks, &*format, &*book, items, at, given)?;
        self.write_container(world, pos, kind, &data);
        self.block_flow(world, pos, None, Cause::Loot);
        self.generated_loot(opener, &table);
        Some(table)
    }

    /// Gives the player who opened a container the trigger of its loot.
    pub(super) fn generated_loot(&mut self, opener: Option<EntityId>, table: &str) {
        if let Some(player) = opener {
            self.deed(player, || Deed::ContainerLoot(table.to_owned()));
        }
    }

    /// The luck of a player, from the effects that they have.
    pub(super) fn luck_of(&self, player: EntityId) -> f32 {
        let effects = self.living_of(player).map(|l| &l.effects);
        let level = |effect| effects.map_or(0, |e| e.level(effect));
        #[expect(clippy::cast_precision_loss, reason = "a few levels")]
        let luck = level(Effect::Luck) as f32 - level(Effect::Unluck) as f32;
        luck
    }

    /// The name of the biome at `pos`.
    pub(super) fn biome_name(&self, world: &str, pos: Pos) -> Option<String> {
        let id = self.chunks.get(world)?.biome(pos)?;
        self.commands.biomes.get(id as usize).cloned()
    }
}

/// Rolls the loot of the container at `pos` of `size` slots and takes the table off its block
/// entity. `choice` replaces the block entity's table, and fills one without a table too.
/// Gives the table and the contents, which the caller writes.
pub(crate) fn unpack_loot(
    chunks: &mut WorldChunks,
    format: &dyn ContainerFormat,
    book: &dyn LootBook,
    items: &ItemTable,
    (world, pos, size): (&str, Pos, u8),
    (choice, biome, explorer): (Option<&ContainerChoice>, Option<&str>, Option<&dyn Explore>),
) -> Option<(String, ContainerData)> {
    let nbt = chunks.block_entity(pos);
    let own = nbt.and_then(|n| format.take_loot(n));
    let used = match (choice, &own) {
        (Some(choice), _) => choice.clone(),
        (None, Some((table, seed, _))) => ContainerChoice {
            table: table.clone(),
            seed: *seed,
            luck: 0.0,
        },
        (None, None) => return None,
    };
    let rest = own.map(|own| own.2);
    let held = rest.as_deref().or(nbt).unwrap_or_default();
    let mut data = format.read(items, held);
    let loot = ContainerLoot {
        world,
        world_seed: chunks.seed(),
        table: &used.table,
        seed: used.seed,
        luck: used.luck,
        biome,
        explorer,
    };
    fill(book, format, items, loot, size, &mut data)?;
    if let Some(rest) = rest {
        chunks.set_block_entity(pos, rest);
    }
    Some((used.table, data))
}

/// Adds the loot to the free slots of `data`. `None` if the table could not be rolled.
pub(super) fn fill(
    book: &dyn LootBook,
    format: &dyn ContainerFormat,
    items: &ItemTable,
    loot: ContainerLoot<'_>,
    size: u8,
    data: &mut ContainerData,
) -> Option<()> {
    let free = (0..usize::from(size))
        .filter(|slot| data.items.iter().all(|(at, _)| usize::from(*at) != *slot))
        .collect();
    let table = loot.table.to_owned();
    let filled = match book.fill(loot, free) {
        Ok(filled) => filled,
        Err(why) => {
            tracing::warn!(
                minecraft.loot_table.id = %table,
                exception.message = %why,
                "a container has no loot"
            );
            return None;
        }
    };
    data.items.extend(filled.into_iter().filter_map(|(at, s)| {
        let stack = format.loot_stack(items, &s.item, s.count, &s.components)?;
        Some((u8::try_from(at).ok()?, stack))
    }));
    Some(())
}
