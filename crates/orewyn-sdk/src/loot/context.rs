//! A roll with what vanilla's loot context holds: the tool, the block, the mob and the place.

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::Vec3;
use crate::blocks::BlockState;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::items::Item;
use crate::world::host::loot::tables;

/// A mob whose drops you roll.
#[derive(Debug, Clone, Copy, Default)]
pub struct LootMob<'a> {
    /// Its type, such as `minecraft:sheep`.
    pub kind: &'a str,
    /// Whether it burns, which cooks its meat.
    pub on_fire: bool,
    /// Whether a sheep is sheared.
    pub sheared: bool,
    /// The wool colour of a sheep, such as `red`.
    pub color: Option<&'a str>,
    /// The size of a slime or magma cube.
    pub size: Option<i32>,
}

/// What a roll knows. A condition that asks for a fact you leave out is false, as in vanilla.
#[derive(Debug, Clone, Copy, Default)]
pub struct LootContext<'a> {
    /// Where the loot comes from. Its biome is what the table sees.
    pub at: Option<Vec3>,
    /// The broken block.
    pub block: Option<BlockState>,
    /// The tool that broke the block, or that a player killer holds.
    pub tool: Option<&'a Item>,
    /// The mob that died.
    pub mob: Option<LootMob<'a>>,
    /// The type of what killed the mob, such as `minecraft:player`.
    pub killer: Option<&'a str>,
    /// The type of what hit, such as `minecraft:arrow`, when it is not the killer.
    pub direct: Option<&'a str>,
    /// The damage type of the last blow, such as `minecraft:fall`.
    pub damage: Option<&'a str>,
    /// Whether a player broke the block, killed or recently hurt the mob, or opened the loot.
    pub by_player: bool,
    /// The looter's luck.
    pub luck: f32,
    /// The radius of the explosion that took the block, which loses some of the drops.
    pub explosion_radius: Option<f32>,
    /// The loot seed. 0 draws from the random sequence of the table.
    pub seed: i64,
}

impl Ctx {
    /// The stacks of one roll of `table` with `context`. `table` is an ID or a table written
    /// out as SNBT or JSON, such as
    /// `{pools:[{rolls:1,entries:[{type:item,name:apple}]}]}`. Nothing appears in the world: drop
    /// them with [`spawn_item`](Ctx::spawn_item) or hand them out. Needs `host:loot/write`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn mine(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     let pickaxe = Item::new("iron_pickaxe");
    ///     let context = LootContext {
    ///         block: Some(ctx.block_state("minecraft:stone")?),
    ///         tool: Some(&pickaxe),
    ///         by_player: true,
    ///         ..LootContext::default()
    ///     };
    ///     for stack in ctx.roll_loot_with(world, "minecraft:blocks/stone", &context)? {
    ///         ctx.spawn_item(world, [0.5, 65.0, 0.5], [0.0, 0.2, 0.0], &stack, 10)?;
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = mine;
    /// ```
    ///
    /// # Errors
    ///
    /// When there is no such table or block state, the world handle is stale or the
    /// permission is missing.
    pub fn roll_loot_with(
        &mut self,
        world: WorldHandle,
        table: &str,
        context: &LootContext<'_>,
    ) -> Result<Vec<Item>, Error> {
        let asked = wit(context)?;
        let rolled = tables::roll_with(world.to_wit(), table, &asked, context.seed)?;
        let items = crate::items::unpack(&rolled)?;
        Ok(items.into_iter().map(|(_, item)| item).collect())
    }

    /// Whether the predicate `predicate` of vanilla or a data pack holds for `context`, as
    /// `execute if predicate` tests it. `predicate` is an ID, or is written out as SNBT or
    /// JSON, such as `{type:'minecraft:random_chance',chance:0.5}`. A condition on a block
    /// reads it from `world` around [`LootContext::at`].
    ///
    /// ```
    /// use orewyn::loot::LootContext;
    /// use orewyn::prelude::*;
    ///
    /// fn wet(ctx: &Ctx, world: WorldHandle, at: Vec3) -> Result<bool, Error> {
    ///     let context = LootContext {
    ///         at: Some(at),
    ///         ..LootContext::default()
    ///     };
    ///     ctx.test_predicate(world, "acme:is_wet", &context)
    /// }
    /// # let _ = wet;
    /// ```
    ///
    /// # Errors
    ///
    /// When there is no such predicate or block state, a written one is wrong, the world
    /// handle is stale or the permission is missing.
    pub fn test_predicate(
        &self,
        world: WorldHandle,
        predicate: &str,
        context: &LootContext<'_>,
    ) -> Result<bool, Error> {
        let asked = wit(context)?;
        Ok(tables::test(
            world.to_wit(),
            predicate,
            &asked,
            context.seed,
        )?)
    }

    /// What the item modifier `modifier` makes of `item`, as `item modify` does. `modifier` is
    /// an ID of vanilla or a data pack, or is written out as SNBT or JSON, such as
    /// `{type:set_count,count:3}`. The answer is
    /// `None` if nothing is left. It puts nothing in the world.
    ///
    /// # Errors
    ///
    /// As [`Ctx::test_predicate`], and when there is no such item modifier.
    pub fn modify_item(
        &self,
        world: WorldHandle,
        modifier: &str,
        item: &Item,
        context: &LootContext<'_>,
    ) -> Result<Option<Item>, Error> {
        let asked = wit(context)?;
        let stacks = crate::inventory::packed_from(core::slice::from_ref(item))?;
        let changed = tables::modify(world.to_wit(), modifier, &stacks, &asked, context.seed)?;
        let changed = crate::items::unpack(&changed)?;
        Ok(changed.into_iter().next().map(|(_, item)| item))
    }
}

impl Ctx {
    /// The whole number that the number provider `provider` gives for `context`, as
    /// `compute ... integer` does. `provider` is the ID of one of vanilla or a data pack, or
    /// one that is written out as JSON or SNBT. `holder` is the score holder of the entity
    /// of the context, such as a player's name, which a `score` provider reads.
    ///
    /// ```
    /// use orewyn::loot::LootContext;
    /// use orewyn::prelude::*;
    ///
    /// fn coal(ctx: &Ctx, world: WorldHandle) -> Result<i32, Error> {
    ///     let context = LootContext::default();
    ///     ctx.compute_int(world, "minecraft:cooking/time_coal", &context, None)
    /// }
    /// # let _ = coal;
    /// ```
    ///
    /// # Errors
    ///
    /// When there is no such provider or block state, or the provider cannot be read.
    /// Also when vanilla's arithmetic fails, such as a division by 0. Also when the world
    /// handle is stale or the permission is missing.
    pub fn compute_int(
        &self,
        world: WorldHandle,
        provider: &str,
        context: &LootContext<'_>,
        holder: Option<&str>,
    ) -> Result<i32, Error> {
        let asked = wit(context)?;
        Ok(tables::integer(
            world.to_wit(),
            provider,
            &asked,
            holder,
            context.seed,
        )?)
    }

    /// As [`compute_int`](Ctx::compute_int), for a float, as `compute ... float` does.
    ///
    /// # Errors
    ///
    /// As [`compute_int`](Ctx::compute_int), and when the value is not finite.
    pub fn compute_float(
        &self,
        world: WorldHandle,
        provider: &str,
        context: &LootContext<'_>,
        holder: Option<&str>,
    ) -> Result<f32, Error> {
        let asked = wit(context)?;
        Ok(tables::float(
            world.to_wit(),
            provider,
            &asked,
            holder,
            context.seed,
        )?)
    }
}

/// The context as the host takes it.
fn wit(context: &LootContext<'_>) -> Result<tables::Context, Error> {
    let tool = context.tool.map_or(&[][..], core::slice::from_ref);
    let mob = context.mob.map(|m| tables::Mob {
        kind: m.kind.to_string(),
        on_fire: m.on_fire,
        sheared: m.sheared,
        color: m.color.map(ToString::to_string),
        size: m.size,
    });
    Ok(tables::Context {
        at: context.at.map(|Vec3 { x, y, z }| (x, y, z)),
        block: context.block.map(|b| b.0),
        tool: crate::inventory::packed_from(tool)?,
        mob,
        killer: context.killer.map(ToString::to_string),
        direct: context.direct.map(ToString::to_string),
        damage: context.damage.map(ToString::to_string),
        by_player: context.by_player,
        luck: context.luck,
        explosion_radius: context.explosion_radius,
    })
}
