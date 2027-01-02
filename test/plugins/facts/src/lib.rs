//! The test plugin of `host:registry`: it tells a player who enters what the host says about a
//! few blocks, items and biomes.
#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:facts")]
struct Facts;

#[orewyn::handlers(id = "test:facts")]
impl Facts {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if event.kind != WorldEventKind::PlayerEntered {
            return;
        }
        for line in lines(ctx, event.player).unwrap_or_else(|e| vec![e.to_string()]) {
            let _ = ctx.tell(event.player, &line);
        }
    }
}

/// Whether an entry of each other registry with tags is in one of its tags.
fn tagged(ctx: &mut Ctx) -> Result<String, Error> {
    let asked = [
        (TagRegistry::Fluid, "lava", "water"),
        (TagRegistry::Biome, "desert", "is_forest"),
        (TagRegistry::Enchantment, "mending", "exclusive_set/damage"),
        (TagRegistry::EntityType, "pig", "skeletons"),
    ];
    let mut out = String::from("tags");
    for (registry, member, tag) in asked {
        let inside = ctx.registry_tagged(registry, member, tag)?;
        let id = format!("minecraft:{member}");
        let listed = ctx.registry_tag(registry, tag)?.contains(&id);
        out += &format!(" {inside}/{listed}");
    }
    Ok(out)
}

/// What the host says a map shows of a state.
fn mapped(ctx: &mut Ctx, state: &str) -> Result<String, Error> {
    let state = ctx.block_state(state)?;
    let facts = ctx.block_properties(state)?;
    Ok(format!("{}/{}", facts.map_color, facts.fluid_map_color))
}

/// Whether the heights of two columns are those of each alone.
fn heights(ctx: &mut Ctx, player: PlayerHandle) -> Result<bool, Error> {
    let world = ctx.world_of(player)?;
    let columns = [BlockPos::new(0, 0, 0), BlockPos::new(1, 0, 0)];
    let together = ctx.heights(world, HeightKind::WorldSurface, &columns)?;
    let mut alone = Vec::new();
    for column in columns {
        alone.push(ctx.height(world, HeightKind::WorldSurface, column)?);
    }
    Ok(together == alone)
}

fn lines(ctx: &mut Ctx, player: PlayerHandle) -> Result<Vec<String>, Error> {
    let stairs = ctx.block_state("minecraft:oak_stairs")?;
    let south = ctx.with_property(stairs, "facing", "south")?;
    let stone = ctx.block_state("minecraft:stone")?;
    let glowstone = ctx.block_state("minecraft:glowstone")?;
    let rock = ctx.block_properties(stone)?;
    let bread = ctx.item_properties("minecraft:bread")?;
    let desert = ctx.biome_id("desert")?;
    let snowy = ctx.biome_id("minecraft:frozen_ocean")?;
    let dry = ctx.biome_climate(desert)?;
    let cold = ctx.biome_climate(snowy)?;
    Ok(vec![
        ctx.block_state_name(south)?,
        format!(
            "stone {} {} {}, glowstone {}",
            rock.solid,
            rock.hardness,
            rock.requires_tool,
            ctx.block_properties(glowstone)?.light_emission
        ),
        format!(
            "bread {} {:?}",
            bread.max_stack,
            bread.food.map(|f| f.nutrition)
        ),
        format!(
            "logs {} {}",
            ctx.block_tagged("oak_log", "logs")?,
            ctx.block_tag("logs")?.contains(&"minecraft:oak_log".into())
        ),
        format!(
            "tool {} {}",
            ctx.correct_tool("", stone)?,
            ctx.correct_tool("iron_pickaxe", stone)?
        ),
        ctx.with_property(stone, "facing", "north")
            .map_or_else(|e| e.to_string(), |_| "changed".into()),
        format!(
            "{} {} {} {}",
            ctx.biome_name(desert)?,
            dry.temperature,
            dry.precipitation,
            dry.increased_fire_burnout
        ),
        format!("{} {}", cold.temperature, cold.frozen),
        format!(
            "map {} {} {} {}",
            mapped(ctx, "minecraft:stone")?,
            mapped(ctx, "minecraft:water")?,
            mapped(ctx, "minecraft:oak_slab[type=bottom,waterlogged=true]")?,
            mapped(ctx, "minecraft:air")?
        ),
        format!("heights {}", heights(ctx, player)?),
        entities(ctx)?,
        tagged(ctx)?,
        ctx.registry_tag(TagRegistry::EntityType, "skeletons")?
            .join(" ")
            .replace("minecraft:", ""),
        slot_facts(ctx)?,
    ])
}

/// What the slot rules of vanilla ask of an item.
fn slot_facts(ctx: &mut Ctx) -> Result<String, Error> {
    let mut items = Vec::new();
    for name in ["coal", "blaze_powder", "glass_bottle", "music_disc_cat"] {
        let item = ctx.item_properties(&format!("minecraft:{name}"))?;
        items.push(format!(
            "{} {} {} {} {}",
            item.fuel,
            item.brewing_fuel,
            item.brewing_bottle,
            item.brewing_ingredient,
            item.jukebox
        ));
    }
    Ok(items.join(", "))
}

fn entities(ctx: &mut Ctx) -> Result<String, Error> {
    let mut kinds = Vec::new();
    for block in ["minecraft:chest", "minecraft:oak_sign", "minecraft:stone"] {
        let state = ctx.block_state(block)?;
        kinds.push(ctx.block_entity_type(state)?);
    }
    Ok(format!("{kinds:?}"))
}
