//! `/sw` drives the saved worlds; each form answers `done`, or why it failed.
#![no_std]

use orewyn::prelude::*;

const NOTE: &str = "test:saved-worlds/note";

#[orewyn::plugin(id = "test:saved-worlds")]
#[derive(Default)]
struct Saved;

fn done(result: Result<(), Error>) -> Result<Text, Error> {
    Ok(match result {
        Ok(()) => text!("done"),
        Err(e) => text!("failed: {e}"),
    })
}

#[orewyn::handlers(id = "test:saved-worlds")]
impl Saved {
    #[orewyn::command("sw create <name:word>")]
    fn create(&mut self, ctx: &mut Ctx, _cmd: &Command, name: &str) -> Result<Text, Error> {
        let options = SavedWorldOptions {
            spawn: "0.5 71 0.5".into(),
            ..SavedWorldOptions::default()
        };
        done(ctx.create_saved_world(name, &options).map(drop))
    }

    #[orewyn::command("sw load <name:word>")]
    fn load(&mut self, ctx: &mut Ctx, _cmd: &Command, name: &str) -> Result<Text, Error> {
        done(ctx.load_world(name).map(drop))
    }

    #[orewyn::command("sw unload <name:word>")]
    fn unload(&mut self, ctx: &mut Ctx, _cmd: &Command, name: &str) -> Result<Text, Error> {
        let world = ctx.world(name)?;
        done(ctx.unload_world(world))
    }

    #[orewyn::command("sw go <name:word>")]
    fn go(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<Text, Error> {
        let world = ctx.world(name)?;
        done(ctx.move_player(cmd.player()?, world))
    }

    /// Writes gold at `x 70 1`.
    #[orewyn::command("sw gold <name:word> <x:int>")]
    fn gold(&mut self, ctx: &mut Ctx, _cmd: &Command, name: &str, x: i32) -> Result<Text, Error> {
        let world = ctx.world(name)?;
        let gold = ctx.block_state("minecraft:gold_block")?;
        done(ctx.set_blocks(world, &[([x, 70, 1], gold)], false))
    }

    #[orewyn::command("sw copy <source:word> <target:word>")]
    fn copy(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        source: &str,
        target: &str,
    ) -> Result<Text, Error> {
        done(ctx.copy_world(source, target))
    }

    #[orewyn::command("sw delete <name:word>")]
    fn delete(&mut self, ctx: &mut Ctx, _cmd: &Command, name: &str) -> Result<Text, Error> {
        done(ctx.delete_saved_world(name))
    }

    /// Keeps a value on the world, or says the one it has.
    #[orewyn::command("sw note <name:word> <value:int>")]
    fn note(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        name: &str,
        value: i32,
    ) -> Result<Text, Error> {
        let world = ctx.world(name)?;
        done(ctx.set_world_data(world, NOTE, value))
    }

    #[orewyn::command("sw read <name:word>")]
    fn read(&mut self, ctx: &mut Ctx, _cmd: &Command, name: &str) -> Result<Text, Error> {
        let world = ctx.world(name)?;
        Ok(match ctx.world_data(world)?.get(NOTE) {
            Some(DataValue::Int(value)) => text!("note: {value}"),
            _ => text!("no note"),
        })
    }

    #[orewyn::command("sw list")]
    fn list(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<Text, Error> {
        let names = ctx.saved_worlds()?.join(" ");
        Ok(text!("saved: [{names}]"))
    }
}
