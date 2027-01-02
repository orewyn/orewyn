//! The test plugins of `host:clients`, `host:settings` and `host:display`:
//! each acts on a player who joins.
#![no_std]

use orewyn::prelude::*;

mod biomes;
mod board;
mod building;
mod builds;
mod changes;
mod chat;
mod chat_words;
mod combat;
mod commands;
mod dialog;
mod effects;
mod environment;
mod events;
mod fakes;
mod hide;
mod hits;
mod interaction;
mod items;
mod life;
mod lightning;
mod links;
mod menu;
mod message_click;
mod names;
mod npc;
mod npc_acts;
mod open_slots;
mod packs;
mod portals;
mod rest;
mod richevents;
mod richtext;
mod run_commands;
mod saves;
mod screen_kinds;
mod screens;
mod spectating;
mod sounds;
mod tab;
mod travel;

use board::{Board, Particles, Scores, TeamMove};
use building::{
    ChangeDrops, ItemsOnBlocks, KeepBlocks, NoDrops, ScrapeCopper, SeeBlocks, StripLog, TakeAxe,
    TakeHoneycomb,
};
use builds::Builds;
use changes::{SeeChanges, SeeKeys, StopChanges};
use chat::{Chat, Held};
use chat_words::{Channels, Emotes};
use combat::{Pacifist, Sturdy};
use commands::Commands;
use dialog::Form;
use effects::{ChangeEffects, KeepEffects, SeeEffects};
use environment::Environment;
use events::{Moves, Payloads, Pings};
use fakes::Fakes;
use hide::Hiding;
use hits::Hits;
use interaction::Hands;
use items::{ClaimItems, KeepItems, SeeItems, UnwornItems};
use life::{KeepAtDeath, NoDeath, NotYet, ToTheEnd};
use lightning::{LightningHarmless, LightningStop};
use links::Links;
use menu::{Operator, Shop};
use message_click::Buttons;
use npc::Guide;
use npc_acts::Actor;
use packs::Packs;
use portals::{Send, Stop, Watch};
use spectating::Spectating;
use rest::{KeepInBed, NoRest};
use richevents::RichEvents;
use richtext::RichText;
use saves::Saver;
use screen_kinds::{Anvil, Kinds, Stations};
use screens::Screens;
use sounds::Sounds;
use tab::TabList;
use travel::Traveller;

use orewyn::settings::SettingsChanged;

fn joined(event: &WorldEvent) -> bool {
    event.other_world.is_empty()
}

/// Kicks every player who joins.
#[orewyn::plugin(id = "test:kicker")]
struct Kicker;

#[orewyn::handlers(id = "test:kicker")]
impl Kicker {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            let _ = ctx.kick(event.player, "Flying is not enabled on this server");
        }
    }
}

/// Kicks every player who joins, with a styled reason.
#[orewyn::plugin(id = "test:styled-kicker")]
struct StyledKicker;

#[orewyn::handlers(id = "test:styled-kicker")]
impl StyledKicker {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            let reason = text!("Flying").color("red").bold();
            let _ = ctx.kick(event.player, reason.then(" is not enabled".into()));
        }
    }
}

/// Moves every player who joins back to a fixed point, and 20 ticks later
/// says where the player is.
#[orewyn::plugin(id = "test:setback")]
#[derive(Default)]
struct Setback {
    sent: Vec<(PlayerHandle, u64)>,
}

#[orewyn::handlers(id = "test:setback")]
impl Setback {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event)
            && ctx
                .teleport(event.player, [3.5, 70.0, -2.5], [90.0, 10.0])
                .is_ok()
        {
            self.sent.push((event.player, ctx.tick()));
        }
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let now = ctx.tick();
        let Some(here) = ctx.query("here") else {
            return;
        };
        let rows: Vec<(PlayerHandle, [u8; 40])> = here
            .players()
            .zip(here.column::<[u8; 40]>("host:player/position").iter())
            .collect();
        let (due, keep): (Vec<_>, Vec<_>) = self.sent.drain(..).partition(|(_, at)| now >= at + 20);
        self.sent = keep;
        for (p, _) in due {
            if let Some((_, row)) = rows.iter().find(|(h, _)| *h == p) {
                let f = |i: usize| f64::from_le_bytes(row[i..i + 8].try_into().unwrap_or([0; 8]));
                let _ = ctx.tell(p, &format!("at {} {} {}", f(8), f(16), f(24)));
            }
        }
    }
}

/// Makes every player who joins creative, then says what it reads back.
#[orewyn::plugin(id = "test:creative")]
#[derive(Default)]
struct Creative {
    waiting: Vec<PlayerHandle>,
    flying: Vec<PlayerHandle>,
}

#[orewyn::handlers(id = "test:creative")]
impl Creative {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) && ctx.set_game_mode(event.player, GameMode::Creative).is_ok() {
            self.waiting.push(event.player);
        }
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let waiting = core::mem::take(&mut self.waiting);
        for p in waiting {
            let mode = ctx.game_mode(p);
            if mode != Ok(GameMode::Creative) {
                self.waiting.push(p);
                continue;
            }
            let instabuild = ctx.abilities(p).is_ok_and(|a| a.instabuild);
            let _ = ctx.tell(p, &format!("creative, instabuild {instabuild}"));
            self.flying.push(p);
        }
        let watching = core::mem::take(&mut self.flying);
        for p in watching {
            if ctx.abilities(p).is_ok_and(|a| a.flying) {
                let _ = ctx.tell(p, "flying");
            } else {
                self.flying.push(p);
            }
        }
    }
}

/// Says what each client said about itself, then that its latency is known.
#[orewyn::plugin(id = "test:info")]
#[derive(Default)]
struct Info {
    waiting: Vec<PlayerHandle>,
}

#[orewyn::handlers(id = "test:info")]
impl Info {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        if let Ok(c) = ctx.client_info(event.player) {
            let text = format!(
                "{} {} [{}] {}",
                c.brand,
                c.locale,
                c.channels.join(" "),
                c.main_hand
            );
            let _ = ctx.tell(event.player, &text);
        }
        self.waiting.push(event.player);
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let waiting = core::mem::take(&mut self.waiting);
        for p in waiting {
            if ctx.latency(p).is_ok_and(|l| l.is_some()) {
                let _ = ctx.tell(p, "latency measured");
            } else {
                self.waiting.push(p);
            }
        }
    }
}

/// Adds a key to its settings, says them to each player who joins and says
/// them again when a file changes.
#[orewyn::plugin(id = "test:config")]
#[derive(Default)]
struct Config {
    joined: Vec<PlayerHandle>,
}

impl Config {
    fn say(&self, ctx: &mut Ctx, player: PlayerHandle, what: &str) {
        let Ok(tree) = ctx.config_tree("config.toml") else {
            return;
        };
        let at = |path: &str| {
            tree.get(path).map(|node| {
                let value = node.as_integer().map(|n| n.to_string());
                let value = value.or_else(|| node.as_str().map(ToString::to_string));
                format!("{}@{}", value.unwrap_or_default(), node.line)
            })
        };
        let text = format!(
            "{what} {:?} {:?} {:?}",
            at("arena.names.1"),
            at("arena.size"),
            ctx.setting("speed")
        );
        let _ = ctx.tell(player, &text);
    }
}

#[orewyn::handlers(id = "test:config")]
impl Config {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            self.joined.push(event.player);
            let added = ctx.add_setting("config.toml", "arena.size", "8", "Players in an arena.");
            self.say(ctx, event.player, &format!("{added:?}"));
        }
    }

    #[orewyn::settings_changed]
    fn changed(&mut self, ctx: &mut Ctx, changed: &SettingsChanged) {
        for player in self.joined.clone() {
            self.say(ctx, player, &changed.files.join(","));
        }
    }
}

/// Adds a key to its settings file, under the TOML name, and to a JSON and a
/// YAML file, and says what each call gave to each player who joins.
#[orewyn::plugin(id = "test:add-settings")]
struct AddSettings;

#[orewyn::handlers(id = "test:add-settings")]
impl AddSettings {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        for path in ["config.toml", "kits.json", "kits.yml"] {
            let added = ctx.add_setting(path, "arena.size", "8", "Players in an arena.");
            let _ = ctx.tell(event.player, &format!("{path} {added:?}"));
        }
    }
}

/// Says its JSON settings and the errors of its files to each player who joins,
/// and again when a file changes.
#[orewyn::plugin(id = "test:json-settings")]
#[derive(Default)]
struct JsonSettings {
    joined: Vec<PlayerHandle>,
}

impl JsonSettings {
    fn say(&self, ctx: &mut Ctx, player: PlayerHandle, what: &str) {
        let at = |path: &str, key: &str| match ctx.config_tree(path) {
            Ok(tree) => tree.get(key).map_or_else(String::new, |node| {
                format!("{}@{}", node.as_str().unwrap_or_default(), node.line)
            }),
            Err(e) => e.to_string(),
        };
        let text = format!(
            "{what} {:?} {} {}",
            ctx.setting("max-speed"),
            at("config.json", "arena.names.1"),
            at("kits/pvp.json", "items.0"),
        );
        let _ = ctx.tell(player, &text);
    }
}

#[orewyn::handlers(id = "test:json-settings")]
impl JsonSettings {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            self.joined.push(event.player);
            self.say(ctx, event.player, "joined");
        }
    }

    #[orewyn::settings_changed]
    fn changed(&mut self, ctx: &mut Ctx, changed: &SettingsChanged) {
        for player in self.joined.clone() {
            self.say(ctx, player, &changed.files.join(","));
        }
    }
}

/// Says to each player who joins a setting of its own and one of its parent.
#[orewyn::plugin(id = "test:settings/child")]
struct ChildSettings;

#[orewyn::handlers(id = "test:settings/child")]
impl ChildSettings {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let text = format!(
            "child {:?} {:?}",
            ctx.setting("alerts"),
            ctx.setting("max-speed")
        );
        let _ = ctx.tell(event.player, &text);
    }
}

/// Says its settings to each player who joins.
#[orewyn::plugin(id = "test:settings")]
struct Settings;

#[orewyn::handlers(id = "test:settings")]
impl Settings {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let speed = ctx.setting_as::<f64>("max-speed");
        let text = format!(
            "{:?} {:?} [{}]",
            speed,
            ctx.setting("alerts"),
            ctx.setting_keys().join(" ")
        );
        let _ = ctx.tell(event.player, &text);
    }
}

/// Shows each player who joins a styled message, an action bar and a title.
#[orewyn::plugin(id = "test:display")]
struct Display;

#[orewyn::handlers(id = "test:display")]
impl Display {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        let p = event.player;
        let hi = text!("Hi").color("gold").bold().then(Text::plain(" there"));
        let _ = ctx.tell(p, &hi);
        let _ = ctx.action_bar(p, &text!("{} online", 3));
        let title = text!("Welcome").color("gold");
        let _ = ctx.title(p, &title, &Text::plain("to the lobby"), [5, 40, 5]);
    }
}

/// Shows each player who joins a boss bar, changes it 5 ticks later and
/// takes it away 10 ticks later.
#[orewyn::plugin(id = "test:bossbar")]
#[derive(Default)]
struct Bossbar {
    shown: Vec<(PlayerHandle, u64)>,
}

#[orewyn::handlers(id = "test:bossbar")]
impl Bossbar {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let name = Text::plain("Round 1");
        if joined(event)
            && ctx
                .boss_bar(event.player, 1, &name, 0.5, BarColor::Red, 10)
                .is_ok()
        {
            self.shown.push((event.player, ctx.tick()));
        }
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        let now = ctx.tick();
        let shown = core::mem::take(&mut self.shown);
        for (p, at) in shown {
            if now == at + 5 {
                let _ = ctx.boss_bar(p, 1, &Text::plain("Round 2"), 0.25, BarColor::Red, 10);
            }
            if now >= at + 10 {
                let _ = ctx.remove_boss_bar(p, 1);
            } else {
                self.shown.push((p, at));
            }
        }
    }
}

/// The same for YAML, whose settings file is `config.yml` or `config.yaml`.
#[orewyn::plugin(id = "test:yaml-settings")]
#[derive(Default)]
struct YamlSettings {
    joined: Vec<PlayerHandle>,
}

impl YamlSettings {
    fn say(&self, ctx: &mut Ctx, player: PlayerHandle, what: &str) {
        let at = |path: &str, key: &str| match ctx.config_tree(path) {
            Ok(tree) => tree.get(key).map_or_else(String::new, |node| {
                format!("{}@{}", node.as_str().unwrap_or_default(), node.line)
            }),
            Err(e) => e.to_string(),
        };
        let file = match ctx.config_tree("config.yml") {
            Ok(_) => "config.yml",
            Err(_) => "config.yaml",
        };
        let text = format!(
            "{what} {:?} {} {}",
            ctx.setting("max-speed"),
            at(file, "arena.names.1"),
            at("kits/pvp.yaml", "items.0"),
        );
        let _ = ctx.tell(player, &text);
    }
}

#[orewyn::handlers(id = "test:yaml-settings")]
impl YamlSettings {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            self.joined.push(event.player);
            self.say(ctx, event.player, "joined");
        }
    }

    #[orewyn::settings_changed]
    fn changed(&mut self, ctx: &mut Ctx, changed: &SettingsChanged) {
        for player in self.joined.clone() {
            self.say(ctx, player, &changed.files.join(","));
        }
    }
}

orewyn::export!(
    Hiding,
    Kicker,
    StyledKicker,
    Setback,
    Creative,
    Info,
    Settings,
    JsonSettings,
    AddSettings,
    YamlSettings,
    ChildSettings,
    Config,
    Display,
    RichText,
    RichEvents,
    Bossbar,
    Board,
    Scores,
    Particles,
    TeamMove,
    Blocks,
    Moves,
    Payloads,
    Pings,
    Operator,
    Shop,
    Form,
    Hands,
    Chat,
    Held,
    Commands,
    Spectating,
    Guide,
    Builds,
    Stop,
    LightningStop,
    LightningHarmless,
    Send,
    Watch,
    NoRest,
    KeepInBed,
    Sounds,
    Traveller,
    Pacifist,
    Sturdy,
    Links,
    Emotes,
    Channels,
    TabList,
    KeepItems,
    SeeItems,
    UnwornItems,
    ClaimItems,
    KeepEffects,
    ChangeEffects,
    SeeEffects,
    Fakes,
    SeeChanges,
    SeeKeys,
    StopChanges,
    Environment,
    KeepBlocks,
    SeeBlocks,
    ItemsOnBlocks,
    TakeHoneycomb,
    TakeAxe,
    StripLog,
    ScrapeCopper,
    ChangeDrops,
    NoDrops,
    Screens,
    Actor,
    Packs,
    Hits,
    Buttons,
    Kinds,
    Anvil,
    Stations,
    NoDeath,
    Saver,
    KeepAtDeath,
    NotYet,
    ToTheEnd
);

/// A chunk that no view reaches, and the block in it that the test storage sets.
const FAR: [i32; 2] = [1000, 1000];
const FAR_BLOCK: [i32; 3] = [16_000, 0, 16_000];

/// Waits until the chunk around a joined player is loaded, then tells the player what the blocks
/// of the world are at some positions (milestone 0.1.0).
#[orewyn::plugin(id = "test:blocks")]
#[derive(Default)]
struct Blocks {
    waiting: Vec<(PlayerHandle, String)>,
    /// Who hears the answer of a fetch.
    asked: Vec<(PlayerHandle, WorldHandle)>,
    /// Who hears, a tick after it, that the fetched chunk is gone.
    after: Vec<(PlayerHandle, WorldHandle, u8)>,
}

#[orewyn::handlers(id = "test:blocks")]
impl Blocks {
    /// Turns a box of the world into desert.
    #[orewyn::command("desert", needs_player)]
    fn desert(&mut self, ctx: &mut Ctx, _cmd: &Command) -> Result<String, Error> {
        biomes::desert(ctx)
    }

    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, _: &mut Ctx, event: &WorldEvent) {
        if joined(event) {
            self.waiting.push((event.player, event.world.clone()));
        }
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        for (player, name) in core::mem::take(&mut self.waiting) {
            let Ok(world) = ctx.world(&name) else {
                continue;
            };
            if !matches!(ctx.block(world, [5, -64, 5]), Ok(Some(_))) {
                self.waiting.push((player, name));
                continue;
            }
            Self::report(ctx, player, world);
            if ctx.fetch_chunks(world, &[FAR, [2000, 2000]]).is_ok() {
                self.asked.push((player, world));
            }
        }
        for (player, world, ticks) in core::mem::take(&mut self.after) {
            if ticks == 0 {
                self.after.push((player, world, 1));
                continue;
            }
            let line = format!("after {:?}", ctx.block(world, FAR_BLOCK).ok());
            let _ = ctx.tell(player, &line);
        }
    }

    /// Reads a chunk that no player holds, during the one tick that it can be read.
    #[orewyn::fetched]
    fn fetched(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<bool>>) {
        for (player, world) in core::mem::take(&mut self.asked) {
            let block = ctx.block(world, FAR_BLOCK).ok().flatten();
            let name = block.and_then(|b| ctx.block_state_name(b).ok());
            let light = ctx.light(world, &[FAR_BLOCK]).ok();
            let entities = ctx.block_entities(world, &[FAR]).map(|e| e.len()).ok();
            // The write of an earlier call is there, also in the section that was read then.
            let written = ctx.block(world, [5, 62, 5]).ok().flatten();
            let written = written.and_then(|b| ctx.block_state_name(b).ok());
            let lines = [
                format!("fetched {:?} {name:?}", reply.result),
                format!("light {light:?}, entities {entities:?}"),
                format!("written {written:?}"),
            ];
            for line in lines {
                let _ = ctx.tell(player, &line);
            }
            self.after.push((player, world, 0));
        }
    }

    fn report(ctx: &mut Ctx, player: PlayerHandle, world: WorldHandle) {
        let stone = ctx.block_state("minecraft:stone").ok();
        let floor = ctx.block(world, [5, -64, 5]).ok().flatten();
        let at =
            |ctx: &mut Ctx, b: Option<BlockState>| b.and_then(|b| ctx.block_state_name(b).ok());
        let lines = [
            format!("floor {:?}", at(ctx, floor)),
            format!(
                "stone at 0: {}",
                ctx.block(world, [5, 0, 5]).ok().flatten() == stone
            ),
            format!("far {:?}", ctx.block(world, [100_000, 0, 5]).ok()),
            format!(
                "height {:?}",
                ctx.height(world, HeightKind::WorldSurface, [5, 0, 5]).ok()
            ),
            format!(
                "biomes {}",
                ctx.biomes(world, &[[5, 0, 5]]).map_or(0, |b| b.len())
            ),
            format!("bad {}", ctx.block_state("minecraft:nope").is_err()),
            Self::write(ctx, world),
        ];
        for line in lines {
            let _ = ctx.tell(player, &line);
        }
    }

    /// Sets one block, which a read of the same call does not see, then asks for one more than
    /// a plugin may write in a tick (milestone 0.2.1).
    fn write(ctx: &mut Ctx, world: WorldHandle) -> String {
        let Ok(air) = ctx.block_state("minecraft:air") else {
            return String::new();
        };
        let before = ctx.block(world, [5, 62, 5]).ok().flatten();
        let one = ctx.set_blocks(world, &[([5, 62, 5], air)], true).is_ok();
        let unseen = before != Some(air) && ctx.block(world, [5, 62, 5]).ok().flatten() == before;
        let many: Vec<_> = core::iter::repeat_n(([5, 61, 5], air), 32_768).collect();
        let over = ctx.set_blocks(world, &many, false).err();
        format!("wrote {one}, unseen {unseen}, over the limit: {over:?}")
    }
}
