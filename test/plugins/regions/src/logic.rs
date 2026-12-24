// The behaviours of the region tests. Included by each crate that builds
// them, so the plugin with hooks and the plugin without share one source.
// The including crate defines `g`, the bindings of its world.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use g::exports::orewyn::plugin::entry::{Requirements, ScopeContext, TickInput, TickOutput};
use g::host::bus::send as bus;
use g::host::log::log as host_log;
use g::host::players::message as message;
use g::host::types::handles::PlayerHandle;
use g::orewyn::plugin::types::{Command, LogLine, WriteColumn};
use orewyn_shared::guest::columns::{Cache, Column, handles, padded_str, u32_at};
use orewyn_shared::guest::state::Single;

pub static STATE: Single<State> = Single::new();

const VISITS: &str = "test:region-visits";

pub struct State {
    pub id: String,
    pub scope: String,
    pub region: u64,
    pub ticks: u32,
    pub seen: Vec<(u32, u32)>,
    pub arrivals: u32,
    pub sent: bool,
    cache: Cache,
}

pub fn new() -> State {
    State {
        id: String::new(),
        scope: String::new(),
        region: 0,
        ticks: 0,
        seen: Vec::new(),
        arrivals: 0,
        sent: false,
        cache: Cache::default(),
    }
}

fn log(level: u8, text: &str) {
    let _ = host_log::write(level, text);
}

fn tell(player: PlayerHandle, text: &str) -> Result<(), String> {
    message::send(player, text)
}

fn player(h: orewyn_shared::guest::columns::Handle) -> PlayerHandle {
    PlayerHandle {
        slot: h.slot,
        generation: h.generation,
    }
}

/// Burns about `thousands` thousand steps of arithmetic.
fn spin(thousands: u32) {
    let mut x = 1u64;
    for i in 0..u64::from(thousands) * 1000 {
        x = core::hint::black_box(x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(i));
    }
    core::hint::black_box(x);
}

pub fn init(id: String) -> Result<Requirements, String> {
    let mut reads = vec!["host:player/profile".to_string()];
    if id.ends_with("-visits") {
        reads.push(VISITS.to_string());
    }
    STATE.with(new, |s| s.id = id);
    Ok(Requirements {
        reads,
        contracts: Vec::new(),
    })
}

pub fn start(context: ScopeContext) -> Result<(), String> {
    STATE.with(new, |s| {
        s.scope = context.scope.clone();
        s.region = context.region_key;
        log(
            2,
            &format!("{} started at {} scope, region {}", s.id, s.scope, s.region),
        );
    });
    Ok(())
}

pub fn tick(input: TickInput) -> Result<TickOutput, String> {
    STATE.with(new, |s| s.run(&input))
}

/// One row of the `players` query: who, their name, their visits.
struct Row {
    handle: orewyn_shared::guest::columns::Handle,
    name: String,
    visits: u32,
}

impl State {
    fn rows(&mut self, input: &TickInput) -> Vec<Row> {
        let Some(q) = input.queries.iter().find(|q| q.query == "players") else {
            return Vec::new();
        };
        let h = self
            .cache
            .handles(b"players", q.handles.clone(), q.handles_unchanged)
            .to_vec();
        let profile = &q.columns[0];
        let profile = self
            .cache
            .column(b"profile", profile.data.clone(), profile.unchanged)
            .to_vec();
        let visits = match q.columns.get(1) {
            Some(v) => self
                .cache
                .column(b"visits", v.data.clone(), v.unchanged)
                .to_vec(),
            None => Vec::new(),
        };
        let names = Column::new(&profile, 32);
        let counts = Column::new(&visits, 4);
        handles(&h)
            .into_iter()
            .enumerate()
            .map(|(i, handle)| Row {
                handle,
                name: names
                    .row(i)
                    .map(|r| padded_str(&r[16..]).to_string())
                    .unwrap_or_default(),
                visits: counts.row(i).and_then(|r| u32_at(r, 0)).unwrap_or(0),
            })
            .collect()
    }

    fn run(&mut self, input: &TickInput) -> Result<TickOutput, String> {
        self.ticks += 1;
        let mut out = TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided: Vec::new(),
            verdict: None,
        };
        let rows = self.rows(input);
        let arrived: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !self.seen.contains(&(r.handle.slot, r.handle.generation)))
            .map(|(i, _)| i)
            .collect();
        self.seen = rows.iter().map(|r| (r.handle.slot, r.handle.generation)).collect();
        let id = self.id.clone();
        if id.ends_with("-visits") {
            self.mark(input, &rows, &mut out);
        }
        let name = id.strip_prefix("test:region-").unwrap_or(&id);
        match name {
            "counter" => self.counter(&rows, &arrived),
            "tell" => self.tell_region(&rows, &arrived),
            "keeper" | "forgetful" => self.keeper(&rows, &arrived),
            "honest" => self.honest(&rows, &arrived),
            "wrong" => self.wrong(&rows, &arrived),
            "visits" => self.visits(&rows, &arrived),
            "outside" => self.outside(input, &rows),
            other => {
                if let Some(n) = other.strip_prefix("work-") {
                    // For benchmarks: a copy with players spends a fixed time each tick.
                    if !rows.is_empty() {
                        spin(n.parse().unwrap_or(1));
                    }
                } else if let Some(to) = other.strip_prefix("bus-to-") {
                    self.bus_to(input, &rows, &arrived, to.parse().unwrap_or(1));
                } else if let Some(at) = other.strip_prefix("trap-") {
                    if !arrived.is_empty() && self.region == at.parse().unwrap_or(0) {
                        core::arch::wasm32::unreachable();
                    }
                    for i in &arrived {
                        let _ = tell(player(rows[*i].handle), &format!("alive in region {}", self.region));
                    }
                }
            }
        }
        out.commands.push(Command::Log(LogLine {
            level: 0,
            message: format!("{id} ran at tick {}", input.tick),
        }));
        Ok(out)
    }

    /// Gives each player a visits component if it has none, and counts it up.
    fn mark(&mut self, input: &TickInput, rows: &[Row], out: &mut TickOutput) {
        if let Some(q) = input.queries.iter().find(|q| q.query == "fresh")
            && q.rows > 0
        {
            out.writes.push(WriteColumn {
                query: "fresh".to_string(),
                component: VISITS.to_string(),
                data: (0..q.rows).flat_map(|_| 1u32.to_le_bytes()).collect(),
            });
        }
        if !rows.is_empty() {
            out.writes.push(WriteColumn {
                query: "players".to_string(),
                component: VISITS.to_string(),
                data: rows.iter().flat_map(|r| (r.visits + 1).to_le_bytes()).collect(),
            });
        }
    }

    /// "N players in region K" for each arrival: N counts the copy's own players.
    fn counter(&mut self, rows: &[Row], arrived: &[usize]) {
        for i in arrived {
            let _ = tell(
                player(rows[*i].handle),
                &format!("{} players in region {}", rows.len(), self.region),
            );
        }
    }

    /// "region K tick N" for each arrival, N counting the ticks of the copy.
    fn tell_region(&mut self, rows: &[Row], arrived: &[usize]) {
        for i in arrived {
            let _ = tell(
                player(rows[*i].handle),
                &format!("region {} tick {}", self.region, self.ticks),
            );
        }
    }

    /// Counts arrivals in memory: a plugin with hooks carries the count
    /// across merges and splits, one without loses it.
    fn keeper(&mut self, rows: &[Row], arrived: &[usize]) {
        for i in arrived {
            self.arrivals += 1;
            let _ = tell(
                player(rows[*i].handle),
                &format!("{} arrivals in region {}", self.arrivals, self.region),
            );
        }
    }

    /// Depends only on the player: the same at every scope.
    fn honest(&mut self, rows: &[Row], arrived: &[usize]) {
        for i in arrived {
            let _ = tell(player(rows[*i].handle), &format!("hello {}", rows[*i].name));
        }
    }

    /// Keeps a count of every player in memory and calls it region-safe.
    fn wrong(&mut self, rows: &[Row], arrived: &[usize]) {
        for i in arrived {
            self.arrivals += 1;
            let _ = tell(
                player(rows[*i].handle),
                &format!("hello {}, arrival {}", rows[*i].name, self.arrivals),
            );
        }
    }

    /// "visits N" for each arrival: the component of the player, which a merge keeps.
    fn visits(&mut self, rows: &[Row], arrived: &[usize]) {
        for i in arrived {
            let _ = tell(
                player(rows[*i].handle),
                &format!("visits {} in region {}", rows[*i].visits, self.region),
            );
        }
    }

    /// Sends one message to the copy in region `to` for each tick with an arrival; a copy that gets messages tells its players.
    fn bus_to(&mut self, input: &TickInput, rows: &[Row], arrived: &[usize], to: u64) {
        if !arrived.is_empty() && self.region != to {
            if let Err(e) = bus::send_region(to, &self.region.to_le_bytes()) {
                log(3, &format!("send failed: {e}"));
            }
        }
        if !input.messages.is_empty() {
            let list: Vec<String> = input
                .messages
                .iter()
                .map(|m| format!("{}:{}", m.from_region, m.seq))
                .collect();
            for r in rows {
                let _ = tell(player(r.handle), &format!("bus {} in region {}", list.join(","), self.region));
            }
        }
    }

    /// A copy outside region 1 sends the handle of its first player to region 1,
    /// which tries to message that player and reports what it got.
    fn outside(&mut self, input: &TickInput, rows: &[Row]) {
        if !self.sent && self.region != 1 && let Some(first) = rows.first() {
            self.sent = true;
            let mut bytes = first.handle.slot.to_le_bytes().to_vec();
            bytes.extend_from_slice(&first.handle.generation.to_le_bytes());
            let _ = bus::send_region(1, &bytes);
        }
        for m in &input.messages {
            let h = handles(&m.payload);
            let Some(h) = h.first() else { continue };
            let result = match tell(player(*h), "hello from another region") {
                Ok(()) => "sent".to_string(),
                Err(e) => e,
            };
            for r in rows {
                let _ = tell(player(r.handle), &format!("result: {result}"));
            }
        }
    }
}
