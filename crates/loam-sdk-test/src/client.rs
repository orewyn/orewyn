//! The simulated clients: players that join and watch, and the server list.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use loam_testclient::{Seen, TestClient};
use loam_world::BlockRegistry;
use tokio::sync::mpsc;

use crate::describe::{ItemNames, describe};
use crate::observe::Observation;
use crate::scenario::{Action, Persona};

pub type Seen2 = Arc<Mutex<Vec<Observation>>>;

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
    /// What this player's client says about itself.
    pub persona: Persona,
    /// The item names, to name what a menu shows.
    pub items: Arc<ItemNames>,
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
        persona,
        items,
    } = shared;
    let mut client = TestClient::connect(addr).await.map_err(|e| e.to_string())?;
    if let Some(brand) = persona.brand {
        client.hello.brand = brand;
        client.hello.channels = persona.channels;
    }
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
                Action::ClickMenu(slot) => {
                    client
                        .click_menu(slot, 0)
                        .await
                        .map_err(|e| e.to_string())?;
                }
                Action::CloseMenu => client.close_menu().await.map_err(|e| e.to_string())?,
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
            // A vanilla client confirms a setback; until it does, its moves are dropped.
            if let Seen::Teleport { id, position, .. } = &seen {
                client
                    .confirm_teleport(*id, *position)
                    .await
                    .map_err(|e| e.to_string())?;
            }
            let kicked = matches!(seen, Seen::Disconnected(_));
            let (kind, value) = describe(seen, &items);
            // Step 0 is the warm-up: joining and placement are not part of the scenario, but
            // a player who is kicked in it is gone for the rest of the run.
            let now = step.load(Ordering::Relaxed);
            if now > 0 || kicked {
                push(&log, now, &name, kind, value);
            }
            if kicked {
                break;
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
