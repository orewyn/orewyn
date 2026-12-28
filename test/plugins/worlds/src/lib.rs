//! One component with the behaviours of the world tests, chosen by the
//! plugin ID that the host passes to `init`.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use orewyn_shared::guest::columns::{Cache, handles};
use orewyn_shared::guest::state::Single;
use orewyn_shared::guest::world_plugin::exports::orewyn::plugin::entry::{
    Guest, Requirements, TickInput, TickOutput,
};
use orewyn_shared::guest::world_plugin::host::log::log as host_log;
use orewyn_shared::guest::world_plugin::host::players::message;
use orewyn_shared::guest::world_plugin::host::types::handles::{PlayerHandle, WorldHandle};
use orewyn_shared::guest::world_plugin::host::worlds::{manage, read};
use orewyn_shared::guest::world_plugin::orewyn::plugin::send;
use orewyn_shared::guest::world_plugin::orewyn::plugin::types::{Verdict, WorldEvent};
use orewyn_shared::guest::world_plugin::orewyn::status::ping::SampleEntry;

const ENTERED: &str = "orewyn:world/player-entered";
const LEFT: &str = "orewyn:world/player-left";

static STATE: Single<State> = Single::new();

struct State {
    id: String,
    counts: Vec<(String, u32)>,
    global: u32,
    waiting: Vec<PlayerHandle>,
    matches: Vec<Match>,
    next_match: u32,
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
            "test:world-sampler" => vec!["host:player/world".to_string()],
            _ => Vec::new(),
        };
        STATE.with(new, |s| s.id = id);
        Ok(Requirements {
            reads,
            contracts: Vec::new(),
            ticks: false,
        })
    }

    fn start() -> Result<(), String> {
        STATE.with(new, |s| log(2, &format!("{} started", s.id)));
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        STATE.with(new, |s| s.run(&input))
    }
}

fn new() -> State {
    State {
        id: String::new(),
        counts: Vec::new(),
        global: 0,
        waiting: Vec::new(),
        matches: Vec::new(),
        next_match: 1,
        cache: Cache::default(),
    }
}

fn tell(player: PlayerHandle, text: &str) {
    if let Err(e) = message::send(player, text) {
        log(3, &format!("message failed: {e}"));
    }
}

orewyn_shared::ping_decisions!(world_plugin);

/// The events of players who joined the instance: they come from no other world.
fn joins(input: &TickInput) -> impl Iterator<Item = &WorldEvent> {
    input
        .events
        .iter()
        .filter(|e| e.event == ENTERED && e.other_world.is_empty())
}

impl State {
    fn run(&mut self, input: &TickInput) -> Result<TickOutput, String> {
        let mut out = TickOutput {
            decided: Vec::new(),
            verdict: None,
        };
        let id = self.id.clone();
        match id.as_str() {
            "test:world-counter" => self.counter(input),
            "test:world-sampler" => self.sampler(input, &mut out),
            "test:world-matchmaker" => self.matchmaker(input),
            other => {
                if other == "test:world-sleeper" {
                    self.sleeper(input, &mut out)?;
                } else if let Some(target) = other.strip_prefix("test:world-mover-") {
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
        let _ = send::log(0, &format!("{id} ran at tick {}", input.tick));
        Ok(out)
    }

    /// Raises an event of its own for a player who joined. Its apply hook, which the tick
    /// gives up, tells the player only then and never returns.
    fn sleeper(&mut self, input: &TickInput, out: &mut TickOutput) -> Result<(), String> {
        if input.apply.is_some() {
            out.verdict = Some(Verdict { failed_check: None });
            for turn in 0..100_000_000_u32 {
                core::hint::black_box(turn);
            }
            self.waiting.drain(..).for_each(|p| tell(p, "still asleep"));
            loop {
                core::hint::spin_loop();
            }
        }
        for e in joins(input) {
            self.waiting.push(e.player);
            send::raise("test:world-sleeper/step", &[])?;
        }
        Ok(())
    }

    /// "N players have entered W" for each player that enters. One copy serves every
    /// world, so it keeps a count for each.
    fn counter(&mut self, input: &TickInput) {
        for e in input.events.iter().filter(|e| e.event == ENTERED) {
            let at = self.counts.iter().position(|(w, _)| *w == e.world_name);
            let at = at.unwrap_or_else(|| {
                self.counts.push((e.world_name.clone(), 0));
                self.counts.len() - 1
            });
            self.counts[at].1 += 1;
            tell(
                e.player,
                &format!(
                    "{} players have entered {}",
                    self.counts[at].1, e.world_name
                ),
            );
        }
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
            ..PingDecision::default()
        });
    }

    /// Moves a player who joins to `orewyn:<target>`; with `second`, only the second to join.
    fn mover(&mut self, input: &TickInput, target: &str, second: bool) {
        for e in joins(input) {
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
        for e in joins(input) {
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
    for e in joins(input) {
        let moved = read::lookup(&format!("orewyn:{target}"))
            .and_then(|w| manage::move_player_to(e.player, w, 3.5, 80.0, 4.5));
        if let Err(err) = moved {
            log(3, &format!("move failed: {err}"));
        }
    }
}

orewyn_shared::guest::world_plugin::export!(Worlds with_types_in orewyn_shared::guest::world_plugin);
