//! `/build` puts a pane of glass, a slab and a zombie on one line; `/shoot` traces rays
//! along it and tells what each meets; `/far <n>` asks for a ray of `n` blocks.
#![no_std]

use orewyn::prelude::*;
use orewyn::rays::{Entities, Ray, RayHit, player_of};

/// The line runs along x at this height and depth.
const Y: f64 = 63.7;
const Z: f64 = 4.5;

#[orewyn::plugin]
#[derive(Default)]
struct Rays;

fn told(ctx: &mut Ctx, hit: Option<&RayHit>) -> String {
    match hit {
        None => "nothing".to_owned(),
        Some(RayHit::Block(hit)) => {
            let name = ctx.block_state_name(orewyn::blocks::BlockState(hit.state));
            let name = name.unwrap_or_else(|e| e.message().to_owned());
            format!(
                "{name} {:?} {:?} {:.2}",
                <[i32; 3]>::from(hit.pos),
                hit.face,
                hit.point.x
            )
        }
        Some(RayHit::Entity(hit)) => {
            let number = hit.number.map(|n| format!(" #{n}")).unwrap_or_default();
            format!("{}{number} {:?} {:.2}", hit.kind, hit.face, hit.point.x)
        }
    }
}

fn line(to: f64) -> Ray {
    Ray::new([0.5, Y, Z], [to, Y, Z]).and_entities()
}

#[orewyn::handlers]
impl Rays {
    #[orewyn::command("build")]
    fn build(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let glass = ctx.block_state("minecraft:glass")?;
        let slab = ctx.block_state("minecraft:oak_slab")?;
        // The ray passes above the slab and meets the glass.
        ctx.set_blocks(world, &[([2, 63, 4], slab), ([4, 63, 4], glass)], false)?;
        ctx.spawn_entity(world, 1, "zombie", [11.5, 63.0, Z], [0.0; 2])?;
        Ok(())
    }

    #[orewyn::command("shoot")]
    fn shoot(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let sender = cmd.player()?;
        let world = ctx.world("orewyn:world")?;
        let glass = ctx.block_state("minecraft:glass")?;
        // The first stops at the glass; the others pass it.
        let at_glass = line(14.0);
        let mut through = line(14.0);
        if let Some(blocks) = &mut through.blocks {
            blocks.through.push(glass.0);
        }
        let mut zombies = through.clone();
        zombies.entities = Some(Entities {
            kinds: Vec::from(["zombie".to_owned()]),
            ..Entities::default()
        });
        let short = Ray::new([0.5, Y, Z], [3.5, Y, Z]).and_entities();
        let hits = ctx.trace(world, &[at_glass, through, zombies, short])?;
        for (n, hit) in hits.iter().enumerate() {
            let text = told(ctx, hit.as_ref());
            ctx.tell(sender, &format!("{n}: {text}"))?;
            if let Some(RayHit::Entity(hit)) = hit
                && let Some(player) = player_of(hit)
            {
                ctx.tell(player, "you were hit")?;
            }
        }
        Ok(())
    }

    #[orewyn::command("far <blocks:int>")]
    fn far(&mut self, ctx: &mut Ctx, cmd: &Command, blocks: i32) -> Result<(), Error> {
        let world = ctx.world("orewyn:world")?;
        let ray = Ray::new([0.5, Y, Z], [f64::from(blocks), Y, Z]);
        let text = match ctx.trace(world, &[ray]) {
            Ok(_) => "traced".to_owned(),
            Err(e) => e.message().to_owned(),
        };
        ctx.tell(cmd.player()?, &text)
    }
}
