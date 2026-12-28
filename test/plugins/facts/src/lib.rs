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
        for line in lines(ctx).unwrap_or_else(|e| vec![e.to_string()]) {
            let _ = ctx.tell(event.player, &line);
        }
    }
}

fn lines(ctx: &mut Ctx) -> Result<Vec<String>, Error> {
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
        entities(ctx)?,
    ])
}

fn entities(ctx: &mut Ctx) -> Result<String, Error> {
    let mut kinds = Vec::new();
    for block in ["minecraft:chest", "minecraft:oak_sign", "minecraft:stone"] {
        let state = ctx.block_state(block)?;
        kinds.push(ctx.block_entity_type(state)?);
    }
    Ok(format!("{kinds:?}"))
}
