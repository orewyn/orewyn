//! One component with the behaviours of the world tests, chosen by the
//! plugin ID that the host passes to `init`.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use orewyn_shared::guest::columns::{Cache, Column, handles, padded_str};
use orewyn_shared::guest::state::Single;
use orewyn_shared::guest::world_plugin::exports::orewyn::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::world_plugin::host::bus::send as bus;
use orewyn_shared::guest::world_plugin::host::log::log as host_log;
use orewyn_shared::guest::world_plugin::host::players::message;
use orewyn_shared::guest::world_plugin::host::types::handles::{PlayerHandle, WorldHandle};
use orewyn_shared::guest::world_plugin::host::worlds::{manage, read};
use orewyn_shared::guest::world_plugin::orewyn::plugin::types::{Command, LogLine, WriteColumn};
use orewyn_shared::guest::world_plugin::orewyn::status::ping::SampleEntry;

const ENTERED: &str = "orewyn:world/player-entered";
const LEFT: &str = "orewyn:world/player-left";

static STATE: Single<State> = Single::new();

struct State {
    id: String,
    world: String,
    counts: Vec<(String, u32)>,
    global: u32,
    here: Vec<(PlayerHandle, String)>,
    waiting: Vec<PlayerHandle>,
    matches: Vec<Match>,
    next_match: u32,
    traps: u32,
    cache: Cache,
}

struct Match {
    world: String,
    handle: WorldHandle,
    players: Vec<PlayerHandle>,
    moved: bool,
    present: u32,
}

struct Worlds;

fn log(level: u8, text: &str) {
    let _ = host_log::write(level, text);
}

impl Guest for Worlds {
    fn init(id: String) -> Result<Requirements, String> {
        let reads = match id.as_str() {
            "test:world-profiles" | "test:world-rogue" => vec!["host:player/profile".to_string()],
            "test:world-sampler" => vec!["host:player/world".to_string()],
            _ => Vec::new(),
        };
        STATE.with(new, |s| s.id = id);
        Ok(Requirements {
            reads,
            contracts: Vec::new(),
        })
    }

    fn start(context: ScopeContext) -> Result<(), String> {
        STATE.with(new, |s| {
            s.world = context.world_name.clone();
            log(
                2,
                &format!(
                    "{} started at {} scope in `{}`",
                    s.id, context.scope, context.world_name
                ),
            );
        });
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        STATE.with(new, |s| s.run(&input))
    }
}

fn new() -> State {
    State {
        id: String::new(),
        world: String::new(),
        counts: Vec::new(),
        global: 0,
        here: Vec::new(),
        waiting: Vec::new(),
        matches: Vec::new(),
        next_match: 1,
        traps: 0,
        cache: Cache::default(),
    }
}

fn tell(player: PlayerHandle, text: &str) {
    if let Err(e) = message::send(player, text) {
        log(3, &format!("message failed: {e}"));
    }
}

orewyn_shared::ping_decisions!(world_plugin);

fn nothing() -> PingDecision {
    PingDecision {
        motd: None,
        version_name: None,
        protocol: None,
        online: None,
        max: None,
        sample: None,
        favicon: None,
    }
}

impl State {
    fn run(&mut self, input: &TickInput) -> Result<TickOutput, String> {
        let mut out = TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided: Vec::new(),
            verdict: None,
        };
        let id = self.id.clone();
        match id.as_str() {
            "test:world-counter" => self.counter(input, false),
            "test:world-leaky" => self.counter(input, true),
            "test:world-profiles" => self.profiles(input),
            "test:world-rogue" => self.rogue(input, &mut out),
            "test:world-sampler" => self.sampler(input, &mut out),
            "test:world-bus" => self.bus(input),
            "test:world-trapper" => self.trapper(input),
            "test:world-matchmaker" => self.matchmaker(input),
            other => {
                if let Some(target) = other.strip_prefix("test:world-mover-") {
                    self.mover(input, target, false);
                } else if let Some(target) = other.strip_prefix("test:world-placer-") {
                    place_at(input, target);
                } else if let Some(target) = other.strip_prefix("test:world-mover2-") {
                    self.mover(input, target, true);
                } else if let Some(n) = other.strip_prefix("test:world-spread-") {
                    self.spread(input, n.parse().unwrap_or(1));
                }
            }
        }
        out.commands.push(Command::Log(LogLine {
            level: 0,
            message: format!("{id} ran at tick {}", input.tick),
        }));
        Ok(out)
    }

    /// "N players have entered W" for each player that enters. Keyed by the
    /// world of the event, so it gives the same answer at instance scope and
    /// at world scope. The leaky one keeps a single counter.
    fn counter(&mut self, input: &TickInput, leaky: bool) {
        for e in input.events.iter().filter(|e| e.event == ENTERED) {
            let n = if leaky {
                self.global += 1;
                self.global
            } else {
                let at = self.counts.iter().position(|(w, _)| *w == e.world_name);
                let at = at.unwrap_or_else(|| {
                    self.counts.push((e.world_name.clone(), 0));
                    self.counts.len() - 1
                });
                self.counts[at].1 += 1;
                self.counts[at].1
            };
            tell(
                e.player,
                &format!("{n} players have entered {}", e.world_name),
            );
        }
    }

    fn names(&mut self, input: &TickInput) -> Vec<String> {
        let Some(q) = input.queries.first() else {
            return Vec::new();
        };
        let col = &q.columns[0];
        let data = self
            .cache
            .column(q.query.as_bytes(), col.data.clone(), col.unchanged)
            .to_vec();
        Column::new(&data, 32)
            .rows()
            .map(|row| padded_str(&row[16..]).to_string())
            .collect()
    }

    /// Tells an entering player who is in the world, from the query rows.
    fn profiles(&mut self, input: &TickInput) {
        let names = self.names(input);
        for e in input.events.iter().filter(|e| e.event == ENTERED) {
            tell(e.player, &format!("here: {}", names.join(", ")));
        }
    }

    /// Writes two rows when it got one, in the arena. The host must refuse it.
    fn rogue(&mut self, input: &TickInput, out: &mut TickOutput) {
        let rows = input.queries.first().map_or(0, |q| q.rows as usize);
        let n = if self.world == "orewyn:arena" {
            rows + 1
        } else {
            rows
        };
        out.writes.push(WriteColumn {
            query: "players".to_string(),
            component: "test:world-mark".to_string(),
            data: vec![1u8; n * 4],
        });
    }

    /// Puts "world: players" lines in the status sample, from `host:player/world`.
    fn sampler(&mut self, input: &TickInput, out: &mut TickOutput) {
        let Some(q) = input.queries.first() else {
            return;
        };
        let col = &q.columns[0];
        let data = self
            .cache
            .handles(q.query.as_bytes(), col.data.clone(), col.unchanged)
            .to_vec();
        let mut lines: Vec<(String, u32)> = Vec::new();
        for h in handles(&data) {
            let w = WorldHandle {
                slot: h.slot,
                generation: h.generation,
            };
            let name = read::id(w).unwrap_or_default();
            match lines.iter_mut().find(|(n, _)| *n == name) {
                Some(l) => l.1 += 1,
                None => lines.push((name, 1)),
            }
        }
        lines.sort();
        let sample: Vec<SampleEntry> = lines
            .into_iter()
            .map(|(n, c)| SampleEntry {
                name: format!("{n}: {c}"),
                uuid: "00000000-0000-0000-0000-000000000000".to_string(),
            })
            .collect();
        out.decided = ping_batch(input, |_| PingDecision {
            sample: Some(sample.clone()),
            ..nothing()
        });
    }

    /// On a join, sends a bus message to the copy in every other world. A
    /// copy that receives messages tells its players what came.
    // complexity: 25, from before the limit (#1446)
    fn bus(&mut self, input: &TickInput) {
        for e in &input.events {
            if e.event == ENTERED {
                self.here.push((e.player, e.world_name.clone()));
                if e.other_world.is_empty() {
                    let all = read::all().unwrap_or_default();
                    for other in all.lines().filter(|w| *w != self.world) {
                        if let Ok(h) = read::lookup(other) {
                            let payload = format!("join in {}", self.world);
                            if let Err(err) = bus::send(h, payload.as_bytes()) {
                                log(3, &format!("bus send failed: {err}"));
                            }
                        }
                    }
                }
            } else if e.event == LEFT {
                self.here.retain(|(p, _)| {
                    (p.slot, p.generation) != (e.player.slot, e.player.generation)
                });
            }
        }
        for m in &input.messages {
            let text = format!(
                "bus from {} seq {}: {}",
                m.from_world,
                m.seq,
                core::str::from_utf8(&m.payload).unwrap_or("?")
            );
            for (p, _) in &self.here {
                tell(*p, &text);
            }
        }
    }

    /// Traps in the arena when a player enters; the lobby copy tells the player it is alive.
    fn trapper(&mut self, input: &TickInput) {
        for e in input.events.iter().filter(|e| e.event == ENTERED) {
            if self.world == "orewyn:arena" {
                self.traps += 1;
                core::arch::wasm32::unreachable();
            }
            tell(e.player, &format!("alive in {}", self.world));
        }
    }

    /// Moves a player who joins to `orewyn:<target>`; with `second`, only the second to join.
    fn mover(&mut self, input: &TickInput, target: &str, second: bool) {
        for e in input
            .events
            .iter()
            .filter(|e| e.event == ENTERED && e.other_world.is_empty())
        {
            self.global += 1;
            if second && self.global != 2 {
                continue;
            }
            match read::lookup(&format!("orewyn:{target}")) {
                Ok(w) => {
                    if let Err(err) = manage::move_player(e.player, w) {
                        log(3, &format!("move failed: {err}"));
                    }
                }
                Err(err) => log(3, &format!("lookup failed: {err}")),
            }
        }
    }

    /// For benchmarks: the k-th player to join goes to `bench:w{k % n}`; world 0 is the default.
    fn spread(&mut self, input: &TickInput, n: u32) {
        for e in input
            .events
            .iter()
            .filter(|e| e.event == ENTERED && e.other_world.is_empty())
        {
            let at = self.global % n.max(1);
            self.global += 1;
            if at == 0 {
                continue;
            }
            let moved = read::lookup(&format!("bench:w{at}"))
                .and_then(|w| manage::move_player(e.player, w));
            if let Err(err) = moved {
                log(3, &format!("move failed: {err}"));
            }
        }
    }

    /// Two players make a match: a temporary world, both moved, unloaded when both left.
    fn matchmaker(&mut self, input: &TickInput) {
        for e in &input.events {
            if e.event == ENTERED && e.other_world.is_empty() {
                self.waiting.push(e.player);
            } else if e.event == LEFT && e.world_name.starts_with("test:match-") {
                for m in self.matches.iter_mut().filter(|m| m.world == e.world_name) {
                    m.present = m.present.saturating_sub(1);
                }
            }
        }
        while self.waiting.len() >= 2 {
            let players: Vec<PlayerHandle> = self.waiting.drain(..2).collect();
            let name = format!("test:match-{}", self.next_match);
            self.next_match += 1;
            match manage::create(&name, None, "", "", "") {
                Ok(handle) => self.matches.push(Match {
                    world: name,
                    handle,
                    players,
                    moved: false,
                    present: 0,
                }),
                Err(e) => log(3, &format!("create failed: {e}")),
            }
        }
        for m in &mut self.matches {
            if !m.moved
                && m.players
                    .iter()
                    .all(|p| manage::move_player(*p, m.handle).is_ok())
            {
                m.moved = true;
                m.present = u32::try_from(m.players.len()).unwrap_or(0);
            }
        }
        let done: Vec<usize> = self
            .matches
            .iter()
            .enumerate()
            .filter(|(_, m)| m.moved && m.present == 0)
            .map(|(i, _)| i)
            .collect();
        for i in done.into_iter().rev() {
            let m = self.matches.remove(i);
            let _ = manage::unload(m.handle);
        }
    }
}

/// Moves a player who joins to a place in `orewyn:<target>`.
fn place_at(input: &TickInput, target: &str) {
    for e in input
        .events
        .iter()
        .filter(|e| e.event == ENTERED && e.other_world.is_empty())
    {
        let moved = read::lookup(&format!("orewyn:{target}"))
            .and_then(|w| manage::move_player_to(e.player, w, 3.5, 80.0, 4.5));
        if let Err(err) = moved {
            log(3, &format!("move failed: {err}"));
        }
    }
}

orewyn_shared::guest::world_plugin::export!(Worlds with_types_in orewyn_shared::guest::world_plugin);
