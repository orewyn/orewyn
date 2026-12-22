//! The simulated clients: players that join and watch, and the server list.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use loam_testclient::{Seen, TestClient};
use loam_world::BlockRegistry;
use tokio::sync::mpsc;

use crate::observe::Observation;
use crate::scenario::Action;

pub type Seen2 = Arc<Mutex<Vec<Observation>>>;

fn describe(seen: Seen) -> (&'static str, String) {
    match seen {
        Seen::Message(t) => ("message", t),
        Seen::ActionBar(t) => ("action-bar", t),
        Seen::BossBar {
            name,
            progress,
            color,
        } => ("boss-bar", format!("{name} {progress:.2} {color}")),
        Seen::BossBarName(n) => ("boss-bar-name", n),
        Seen::BossBarProgress(p) => ("boss-bar-progress", format!("{p:.2}")),
        Seen::BossBarRemoved => ("boss-bar-removed", String::new()),
        Seen::Sidebar(t) => ("sidebar", t),
        Seen::SidebarLine(t, score) => ("sidebar-line", format!("{score} {t}")),
        Seen::SidebarLineRemoved => ("sidebar-line-removed", String::new()),
        Seen::SidebarRemoved => ("sidebar-removed", String::new()),
        Seen::Team {
            prefix,
            suffix,
            color,
            members,
            ..
        } => (
            "team",
            format!(
                "{prefix}|{suffix} {} {}",
                color.unwrap_or_default(),
                members.join(",")
            ),
        ),
        Seen::TeamJoined(_, names) => ("team-joined", names.join(",")),
        Seen::TeamLeft(_, names) => ("team-left", names.join(",")),
        Seen::TeamRemoved(_) => ("team-removed", String::new()),
        Seen::Particles(name, (x, y, z), _, count) => (
            "particles",
            format!("{count} {name} at {x:.1},{y:.1},{z:.1}"),
        ),
        Seen::Title {
            title, subtitle, ..
        } => ("title", format!("{title} / {subtitle}")),
        Seen::Respawn {
            dimension,
            position,
            ..
        } => (
            "respawn",
            format!(
                "{dimension} at {:.1},{:.1},{:.1}",
                position.0, position.1, position.2
            ),
        ),
        Seen::Disconnected(r) => ("disconnected", r),
        Seen::Teleport {
            position, rotation, ..
        } => (
            "teleport",
            format!(
                "{:.1},{:.1},{:.1} looking {:.1},{:.1}",
                position.0, position.1, position.2, rotation.0, rotation.1
            ),
        ),
        Seen::Ping(n) => ("ping", n.to_string()),
        Seen::BlockAck(n) => ("block-ack", n.to_string()),
        Seen::GameMode(m) => ("game-mode", m.to_string()),
        Seen::Abilities {
            may_fly,
            flying,
            instabuild,
            fly_speed,
        } => (
            "abilities",
            format!(
                "may-fly {may_fly}, flying {flying}, instabuild {instabuild}, fly-speed {fly_speed}"
            ),
        ),
    }
}

/// The text of a block state: `name[k=v,...]`.
fn block_text(blocks: &BlockRegistry, id: u32) -> String {
    let name = blocks.block_name(id).unwrap_or("unknown");
    match blocks.state(id) {
        Some(s) if !s.properties.is_empty() => {
            let props: Vec<String> = s
                .properties
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            format!("{name}[{}]", props.join(","))
        }
        _ => name.to_owned(),
    }
}

/// An `ObserveBlock` that waits for its chunk: the step it was asked in, and the position.
type Pending = (u64, (i32, i32, i32));

fn observe(
    client: &TestClient,
    blocks: &BlockRegistry,
    log: &Seen2,
    name: &str,
    p: &mut Vec<Pending>,
) {
    p.retain(|(step, (x, y, z))| {
        let Some(id) = client.block_at(*x, *y, *z) else {
            return true;
        };
        push(
            log,
            *step,
            name,
            "block",
            format!("{x},{y},{z} {}", block_text(blocks, id)),
        );
        false
    });
}

/// What every simulated player of a run shares.
#[derive(Clone)]
pub struct Shared {
    /// The scenario step now running; 0 is the warm-up.
    pub step: Arc<AtomicU64>,
    /// Where observations go.
    pub log: Seen2,
    /// Set when the run ends.
    pub halt: Arc<AtomicBool>,
    /// How many players have joined.
    pub joined: Arc<AtomicU64>,
    /// The block states, to name what a player observes.
    pub blocks: Arc<BlockRegistry>,
}

/// A player: joins, then reads what the instance shows and does what the script says.
pub async fn player(
    name: String,
    addr: std::net::SocketAddr,
    shared: Shared,
    mut commands: mpsc::UnboundedReceiver<Action>,
) -> Result<(), String> {
    let Shared {
        step,
        log,
        halt,
        joined,
        blocks,
    } = shared;
    let mut client = TestClient::connect(addr).await.map_err(|e| e.to_string())?;
    client
        .login(&name, |_, _| {})
        .await
        .map_err(|e| e.to_string())?;
    client.configure(None).await.map_err(|e| e.to_string())?;
    client.join().await.map_err(|e| e.to_string())?;
    joined.fetch_add(1, Ordering::Relaxed);
    let mut pending: Vec<Pending> = Vec::new();
    while !halt.load(Ordering::Relaxed) {
        while let Ok(action) = commands.try_recv() {
            match action {
                Action::MoveTo(x, y, z) => {
                    client.move_to(x, y, z).await.map_err(|e| e.to_string())?;
                }
                Action::ObserveBlock(x, y, z) => {
                    pending.push((step.load(Ordering::Relaxed), (x, y, z)));
                }
            }
        }
        observe(&client, &blocks, &log, &name, &mut pending);
        if let Some(seen) = client
            .next_seen(Duration::from_millis(30))
            .await
            .map_err(|e| e.to_string())?
        {
            let (kind, value) = describe(seen);
            // Step 0 is the warm-up: joining and placement are not part of the scenario.
            let now = step.load(Ordering::Relaxed);
            if now > 0 {
                push(&log, now, &name, kind, value);
            }
        }
    }
    for (at, (x, y, z)) in pending {
        push(&log, at, &name, "block", format!("{x},{y},{z} unloaded"));
    }
    Ok(())
}

pub fn push(log: &Seen2, step: u64, subject: &str, kind: &str, value: String) {
    if let Ok(mut l) = log.lock() {
        l.push(Observation {
            step,
            subject: subject.to_owned(),
            kind: kind.to_owned(),
            value,
        });
    }
}

pub async fn status(addr: std::net::SocketAddr) -> Result<String, String> {
    let mut c = TestClient::connect(addr).await.map_err(|e| e.to_string())?;
    let s = c.status().await.map_err(|e| e.to_string())?;
    let sample: Vec<String> = s["players"]["sample"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["name"].as_str().map(str::to_owned))
        .collect();
    Ok(format!(
        "{} | {} | online {} | {}",
        s["description"],
        s["version"]["name"].as_str().unwrap_or_default(),
        s["players"]["online"],
        sample.join(", ")
    ))
}
