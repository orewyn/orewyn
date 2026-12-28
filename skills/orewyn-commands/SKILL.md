---
name: orewyn-commands
description: Use when adding a command to an orewyn plugin: the #[orewyn::command] attribute, typed arguments, replies, operator levels and named permissions.
---
Preview: this API can still change.

# Add a command

A method with `#[orewyn::command("...")]` in the handlers block is a command. The instance checks what was typed, completes it, lists it in `/help` for those who may run it and calls the method with typed arguments. Do not write a `[commands]` table (there is none), do not handle `orewyn:player/command` for your own commands and never split the line yourself.

## Steps

1. In `Cargo.toml` set `features = ["world-plugin"]` (or `stateful-world-plugin`) on `orewyn`.
2. In `orewyn.toml` request `host:display/write` for replies, and what your command's body calls.
3. Write the method. Return the message for the sender.
4. Test with `orewyn-testing`.

```toml manifest
[[plugin]]
id = "acme:warps"
version = "0.1.0"

[plugin.permissions]
request = ["host:display/write", "host:clients/manage"]

[plugin.named-permissions]
"acme:warp-admin" = 2
```

```rust,ignore
// skills/orewyn-commands/examples/warps/src/lib.rs
#[orewyn::plugin]
struct Warps;

#[orewyn::handlers]
impl Warps {
    /// Goes to a place.
    #[orewyn::command("warp <place:spawn|arena>", needs_player)]
    fn warp(&mut self, ctx: &mut Ctx, cmd: &Command, place: &str) -> Result<Text, Error> {
        let x = if place == "spawn" { 0.5 } else { 40.5 };
        ctx.teleport(cmd.player()?, [x, 100.0, 0.5], [0.0, 0.0])?;
        Ok(text!("Welcome to {place}"))
    }

    #[orewyn::command(
        "warp send <who:players> <to:position>",
        permission = "acme:warp-admin"
    )]
    fn send(
        &mut self,
        ctx: &mut Ctx,
        _cmd: &Command,
        who: &[PlayerHandle],
        to: Vec3,
    ) -> Result<Text, Error> {
        for player in who {
            ctx.teleport(*player, to, [0.0, 0.0])?;
        }
        Ok(text!("Sent {} players", who.len()))
    }
}
```

Test a command by running it: `.at(step, "alice", Action::Command("warp arena".into()))`, then read `view.messages("alice")` (`examples/warps/tests`).

## Patterns

A command that changes something answers with `cmd.succeed(ctx, message)` instead of returning it: the sender, the other operators and the log hear it as for a built-in command, as the game rules `send_command_feedback` and `log_admin_commands` say. A question returns its answer and tells nobody else.

Text arguments become values with `orewyn::values` (`host:registry/read`): `ctx.parse_text` for `component`, `ctx.parse_item` for `item` (which may carry `[components]`), `ctx.parse_item_predicate(..)?.matches(&item)` for `item_predicate`, `ctx.parse_particle` for `particle` (block particles need `host:blocks/read`) and `ctx.parse_snbt` for `nbt`.

A chain such as that of `execute` is a `<chain:text>` that the plugin splits: `cmd.resolve(ctx, &source, &[Words::Entities(..), Words::Position(..), Words::Rotation(..)])` resolves words for a changed source, returns a `Ticket`, and `#[orewyn::resolved] fn(&mut self, ctx, resolved: &Resolved)` gets `resolved.answer` (`ticket`, `result` with `cmd::Arg` values or an `Error`); `resolved.run` goes on. At most 128 words and 65,536 matched entities and players a call, else the result is an error. Needs `host:commands/run`. A plugin gets at most 64 answers a tick; the rest come in later ticks, after a waiting command has ended.

The name (lower case), then words and `<name:kind>`, with `name` lower case. Words and choices may have capitals, as vanilla's `friendlyFire`, and are matched as typed. A word can also be `*` alone, as in vanilla's `random reset *`; the name cannot. Kinds: `word`, `a|b|c` and `text` (last) give `&str` or `String`; `int`, `int(1..5)` give `i32` or `i64`; `bool` gives `bool`; `player` gives `PlayerHandle`; `players` gives `&[PlayerHandle]` or `Vec<PlayerHandle>` (both take a name or a selector such as `@a[distance=..5]`, which needs level 2; `ctx.player_name(player)` names a target in the answer and `ctx.online_players()` gives everyone, with `host:players/state`; `ctx.seed(world)`, `ctx.game_time(world)` and `ctx.world_of(player)` with `host:worlds/read`); `position` gives `Vec3` (a whole x or z without `~` is the middle of the block, as in vanilla); `decimal` and `decimal(0..1)` give `f64`; `duration` (`90`, `4.5s`, `2d`) gives `orewyn::cmd::Duration`; `item` (with any components), `block` and `world` give the ID or state as `&str`; `entity` gives `orewyn::cmd::Entity` and `entities` `&[Entity]` (UUID, type, position, player handle); `offline_player` gives `orewyn::cmd::Profile` (UUID, name, handle if online); `score_holder` and `score_holders` take vanilla's score holders (any name, a UUID, a selector, `*` for everyone with a score in `score_holders`) and give the scoreboard's names as `&str` and `&[String]`. For vanilla's other types: `block_pos` `BlockPos`; `column_pos`/`vec2` `[i32; 2]`/`[f64; 2]`; `rotation` `Rotation`, `angle` `f64`; `int_range`/`float_range` `orewyn::cmd::Range`; `message` (last, selectors replaced); `id`, `resource(<registry>)`, `resource_or_tag(<registry>)` (namespaced `&str`); `string`, `uuid`, `swizzle`, `component`, `nbt`, `nbt_tag`, `nbt_path`, `item_predicate`, `block_predicate`, `structure`, `biome`, `poi`, `slot`, `slots`, `particle` (`&str`, SNBT checked). A last argument written `[name:kind]` may be left out and takes an `Option`. One parameter for each argument, in order, after `ctx` and `cmd`. Methods with one name are forms of one command; literal words beat arguments. `alias = "tp"` in the attribute runs the method under a second name too; give it once for each name.

## Completions of your own

The client completes choices, players, items and blocks by itself. For words that the plugin knows only when asked, add a method with the command's exact pattern and the argument's name. It returns the words; the instance keeps those that start with what is typed. Needs `host:display/write`.

```rust,ignore
// skills/orewyn-commands/examples/warps/src/lib.rs
    #[orewyn::suggests("home <name:word>", "name")]
    fn homes(&mut self, _ctx: &mut Ctx, _at: &PlayerCommandSuggest) -> Vec<String> {
        // A real plugin lists the homes of `at.player`.
        Vec::from([String::from("base")])
    }
```

## Options

- The description is the first doc comment line, or `description = "..."`.
- `level = 0..4` or `permission = "vendor:name"` from `[plugin.named-permissions]`, not both. A name is visible ASCII, with no space. One plugin declares a name; two that declare it, or the generated name of the other's command, do not load together. Admins change levels with `[commands.permissions]`. A click that runs a command (text, button, book) needs no permission; the client asks an operator first only when the command needs a level, so a command everyone may run that costs the player something asks for itself.
- The return is `()`, `Text`, `String`, `&str` or a `Result` of one; an `Err` shows in red. `cmd.reply(ctx, ...)` sends more. `cmd.sender` is the player who sent the line, or `None` for standard input and RCON, which run every command unless it says `needs_player`. A method that acts on a player says `needs_player` and reads `cmd.player()?`, the player that `@s` means, which `execute as` changes.
- `/execute` and functions run plugin commands. `cmd.executor()`, `cmd.world()`, `cmd.position()`, `cmd.rotation()` and `cmd.level()` say as whom and where; act there, not where the sender stands. In a function the command says nothing.
- Its result, which `return run` reads, is 1, or 0 for an `Err`; `cmd.set_result(ctx, n)` gives a count. Needs `host:display/write`. Another plugin's number reaches neither its answer nor its result.
- To answer after `ctx.fetch_data`, a database reply or any other later answer, keep `let later = cmd.later(ctx);` (type `orewyn::cmd::Later`) after the calls that can fail, then `later.reply(ctx, ...)`, `later.set_result(ctx, n)` and `later.done(ctx)`. Without `done`, standard input and RCON wait 100 ticks. A command that `execute` or a function runs does not wait.
- To run another command, `cmd.run(ctx, source, line, tag)` with a clone of `cmd.source()` changed as needed; `ctx.run_command` outside a command. `#[orewyn::command_ran]` gets `Ran { tag, result, console }` when `tag` is not 0 (for `function`, `result` is what the functions return, added up); pass the result on with `ctx.command_result(console, result)`. The line runs after the method returns, at level 2 at most, except that a player of level 3 or 4 who typed this command keeps their level in the same tick. Needs `host:commands/run`. A plugin gets at most 64 answers a tick; the rest come in later ticks, after a waiting command has ended. Its lines run at most 64 plugin commands a tick; one over that fails with result 0.
- A click on a sign runs commands too, at operator level 2, with `~` at the middle of the sign and `cmd.sign` set. `cmd.reply` and the return value then say nothing; check `cmd.sign` before you message the sender another way.

## Limits

A name may not be another plugin's or that of a command that operates the instance (such as `stop`, `kick` or `transfer`). The name of another built-in command, such as `give` or `teleport`, replaces it, aliases (`tp`) included. RCON shows what the command says while it runs, or until `done` after `cmd.later`. An item takes no components, and an ID is not checked against its registry.

## Does not cover

Watching or cancelling any command (`orewyn:player/command`) and other events: `orewyn-game-logic`. Guides: [events](../../docs/guides/sdk/events.md), [commands for admins](../../docs/guides/commands.md), [the call for each vanilla command](../../docs/guides/sdk/vanilla-commands.md).
