//! The simulated clients: players that join and watch, and the server list.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use loam_model::marked_tick;
use loam_testclient::{Seen, TestClient};
use loam_world::BlockRegistry;
use tokio::sync::{mpsc, oneshot};

use crate::clock::Grid;
use crate::describe::{ItemNames, block_text, describe};
use crate::observe::Observation;
use crate::scenario::{Action, Persona};

pub type Seen2 = Arc<Mutex<Vec<Observation>>>;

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

/// An action and the step that scripts it: a player that gets to it late still files what
/// it observes under that step.
pub type Command = (u64, Action);

/// What every simulated player of a run shares.
#[derive(Clone)]
pub struct Shared {
    /// Where observations go.
    pub log: Seen2,
    /// The ticks of the steps; set before any player joins the world.
    pub grid: Arc<OnceLock<Grid>>,
    /// How many players have logged in.
    pub logged_in: Arc<AtomicU64>,
    /// How many players have joined.
    pub joined: Arc<AtomicU64>,
    /// The block states, to name what a player observes.
    pub blocks: Arc<BlockRegistry>,
    /// What this player's client says about itself.
    pub persona: Persona,
    /// The item names, to name what a menu shows.
    pub items: Arc<ItemNames>,
}

/// Makes the client say what the persona says about itself.
fn introduce(client: &mut TestClient, persona: &Persona) {
    if let Some(brand) = &persona.brand {
        client.hello.brand.clone_from(brand);
        client.hello.channels.clone_from(&persona.channels);
    }
}

/// Does what one step of the script says. A block to observe waits until the player has it.
async fn act(
    client: &mut TestClient,
    step: u64,
    action: Action,
    pending: &mut Vec<Pending>,
) -> Result<(), String> {
    let done = match action {
        Action::MoveTo(x, y, z) => client.move_to(x, y, z).await,
        Action::Command(line) => client.command(&line).await,
        Action::ClickMenu(slot) => client.click_menu(slot, 0).await,
        Action::CloseMenu => client.close_menu().await,
        Action::ObserveBlock(x, y, z) => {
            pending.push((step, (x, y, z)));
            Ok(())
        }
    };
    done.map_err(|e| e.to_string())
}

/// Records what a player saw in `step`. `true` when the player is gone.
async fn heard(
    client: &mut TestClient,
    shared: &Shared,
    name: &str,
    step: u64,
    seen: Seen,
) -> Result<bool, String> {
    let gone = matches!(seen, Seen::Disconnected(_));
    // A vanilla client confirms a setback; until it does, its moves are dropped.
    if let Seen::Teleport { id, position, .. } = &seen {
        client
            .confirm_teleport(*id, *position)
            .await
            .map_err(|e| e.to_string())?;
    }
    let (kind, value) = describe(seen, &shared.items);
    // Step 0 is the warm-up: joining and placement are not part of the scenario, but a
    // player who is kicked in it is gone for the rest of the run.
    if step > 0 || gone {
        push(&shared.log, step, name, kind, value);
    }
    Ok(gone)
}

/// A player: logs in, waits for `go`, joins, then reads what the instance shows and does what
/// the script says, until the mark of the last tick of the run.
pub async fn player(
    name: String,
    addr: std::net::SocketAddr,
    shared: Shared,
    go: oneshot::Receiver<()>,
    mut commands: mpsc::UnboundedReceiver<Command>,
) -> Result<(), String> {
    let mut client = TestClient::connect(addr).await.map_err(|e| e.to_string())?;
    introduce(&mut client, &shared.persona);
    client
        .login(&name, |_, _| {})
        .await
        .map_err(|e| e.to_string())?;
    shared.logged_in.fetch_add(1, Ordering::Relaxed);
    go.await.map_err(|e| e.to_string())?;
    client.configure(None).await.map_err(|e| e.to_string())?;
    client.join().await.map_err(|e| e.to_string())?;
    shared.joined.fetch_add(1, Ordering::Relaxed);
    let mut pending: Vec<Pending> = Vec::new();
    // The last tick that is over: what arrives now is of the tick after it.
    let mut over = 0;
    loop {
        while let Ok((step, action)) = commands.try_recv() {
            act(&mut client, step, action, &mut pending).await?;
        }
        observe(&client, &shared.blocks, &shared.log, &name, &mut pending);
        let next = client
            .next_seen(Duration::from_millis(30))
            .await
            .map_err(|e| e.to_string())?;
        let Some(grid) = shared.grid.get() else {
            // Joining is not part of the scenario, but a player who is kicked in it is gone
            // for the rest of the run.
            if let Some(seen @ Seen::Disconnected(_)) = next {
                let (kind, value) = describe(seen, &shared.items);
                push(&shared.log, 0, &name, kind, value);
                break;
            }
            continue;
        };
        match next {
            Some(Seen::Ping(id)) if marked_tick(id).is_some() => {
                over = marked_tick(id).unwrap_or(over);
                if over >= grid.end() {
                    break;
                }
            }
            Some(seen) => {
                if heard(&mut client, &shared, &name, grid.step_of(over + 1), seen).await? {
                    break;
                }
            }
            None => {}
        }
    }
    for (at, (x, y, z)) in pending {
        push(
            &shared.log,
            at,
            &name,
            "block",
            format!("{x},{y},{z} unloaded"),
        );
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
