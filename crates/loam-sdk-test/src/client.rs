//! The simulated clients: players that join and watch, and the server list.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use loam_testclient::{Seen, TestClient};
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

/// A player: joins, then reads what the instance shows and does what the script says.
pub async fn player(
    name: String,
    addr: std::net::SocketAddr,
    step: Arc<AtomicU64>,
    log: Seen2,
    halt: Arc<AtomicBool>,
    mut commands: mpsc::UnboundedReceiver<Action>,
    joined: Arc<AtomicU64>,
) -> Result<(), String> {
    let mut client = TestClient::connect(addr).await.map_err(|e| e.to_string())?;
    client
        .login(&name, |_, _| {})
        .await
        .map_err(|e| e.to_string())?;
    client.configure(None).await.map_err(|e| e.to_string())?;
    client.join().await.map_err(|e| e.to_string())?;
    joined.fetch_add(1, Ordering::Relaxed);
    while !halt.load(Ordering::Relaxed) {
        while let Ok(Action::MoveTo(x, y, z)) = commands.try_recv() {
            client.move_to(x, y, z).await.map_err(|e| e.to_string())?;
        }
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
