//! The example lobby: two plugins in one component, chosen by the plugin ID.
//!
//! `example:lobby` runs at world scope and greets each player who enters
//! its world. `example:matches` runs at instance scope and sends each two
//! players who join to a temporary match world.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use loam_guest::state::Single;
use loam_guest::world_plugin::exports::loam::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use loam_guest::world_plugin::host::players::message;
use loam_guest::world_plugin::host::types::handles::{PlayerHandle, WorldHandle};
use loam_guest::world_plugin::host::worlds::{manage, read};

const ENTERED: &str = "loam:world/player-entered";
const LEFT: &str = "loam:world/player-left";

static STATE: Single<State> = Single::new();

struct State {
    id: String,
    world: Option<WorldHandle>,
    waiting: Vec<PlayerHandle>,
    matches: Vec<Match>,
    next: u32,
}

struct Match {
    name: String,
    handle: WorldHandle,
    players: Vec<PlayerHandle>,
    moved: bool,
    present: u32,
}

struct Lobby;

fn new() -> State {
    State {
        id: String::new(),
        world: None,
        waiting: Vec::new(),
        matches: Vec::new(),
        next: 1,
    }
}

impl Guest for Lobby {
    fn init(id: String) -> Result<Requirements, String> {
        STATE.with(new, |s| s.id = id);
        Ok(Requirements {
            reads: Vec::new(),
            contracts: Vec::new(),
        })
    }

    fn start(context: ScopeContext) -> Result<(), String> {
        STATE.with(new, |s| {
            if context.scope == "world" {
                s.world = Some(context.world_handle);
            }
        });
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        STATE.with(new, |s| s.run(&input));
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided: Vec::new(),
            verdict: None,
        })
    }
}

impl State {
    fn run(&mut self, input: &TickInput) {
        if self.id == "example:lobby" {
            self.greet(input);
        } else {
            self.matches(input);
        }
    }

    /// "Welcome to <world>. N players here." for each player who enters.
    fn greet(&self, input: &TickInput) {
        let Some(world) = self.world else { return };
        for e in input.events.iter().filter(|e| e.event == ENTERED) {
            let count = read::player_count(world).unwrap_or(0);
            let _ = message::send(e.player, &format!("Welcome to {}. {count} players here.", e.world_name));
        }
    }

    fn matches(&mut self, input: &TickInput) {
        for e in &input.events {
            if e.event == ENTERED && e.other_world.is_empty() {
                self.waiting.push(e.player);
            } else if e.event == LEFT && e.world_name.starts_with("example:match-") {
                for m in self.matches.iter_mut().filter(|m| m.name == e.world_name) {
                    m.present = m.present.saturating_sub(1);
                }
            }
        }
        while self.waiting.len() >= 2 {
            let players: Vec<PlayerHandle> = self.waiting.drain(..2).collect();
            let name = format!("example:match-{}", self.next);
            self.next += 1;
            if let Ok(handle) = manage::create(&name, "") {
                self.matches.push(Match { name, handle, players, moved: false, present: 0 });
            }
        }
        for m in &mut self.matches {
            if !m.moved && m.players.iter().all(|p| manage::move_player(*p, m.handle).is_ok()) {
                m.moved = true;
                m.present = u32::try_from(m.players.len()).unwrap_or(0);
            }
        }
        let (done, keep): (Vec<Match>, Vec<Match>) =
            core::mem::take(&mut self.matches).into_iter().partition(|m| m.moved && m.present == 0);
        self.matches = keep;
        for m in done {
            let _ = manage::unload(m.handle);
        }
    }
}

loam_guest::world_plugin::export!(Lobby with_types_in loam_guest::world_plugin);
