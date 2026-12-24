//! A local stand-in for the Minecraft services: the discovery document, the
//! session check and the profile lookups by name and by ID, over plain HTTP.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use crate::protocol::Uuid;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

type Joins = Arc<Mutex<BTreeMap<(String, String), Uuid>>>;
/// The players the stub knows, by their name in lower case.
type Profiles = Arc<Mutex<BTreeMap<String, (String, Uuid)>>>;

#[derive(Debug, Clone, Default)]
struct State {
    joins: Joins,
    profiles: Profiles,
    down: Arc<AtomicBool>,
}

/// The stub. It answers until dropped.
pub struct StubSessionService {
    addr: SocketAddr,
    state: State,
    task: JoinHandle<()>,
}

impl StubSessionService {
    /// Starts the stub on a free local port.
    ///
    /// # Errors
    ///
    /// Fails if no port can be bound.
    pub async fn start() -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let state = State::default();
        let shared = state.clone();
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(stream, addr, shared.clone()));
            }
        });
        Ok(Self { addr, state, task })
    }

    /// Adds a player whom the lookup by name finds.
    pub fn register(&self, name: &str, id: Uuid) {
        self.state
            .profiles
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(name.to_ascii_lowercase(), (name.to_owned(), id));
    }

    /// The URL to put in `services-discovery-url`.
    #[must_use]
    pub fn discovery_url(&self) -> String {
        format!("http://{}/discovery", self.addr)
    }

    /// Records that `name` joined with `server_id`, as the session service
    /// does when a vanilla client calls `join`.
    pub fn join(&self, name: &str, server_id: &str, id: Uuid) {
        self.state
            .joins
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert((name.to_owned(), server_id.to_owned()), id);
    }

    /// Makes every session check and lookup fail with 503, or work again.
    pub fn set_down(&self, down: bool) {
        self.state.down.store(down, Ordering::Relaxed);
    }
}

impl Drop for StubSessionService {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn answer(mut stream: TcpStream, addr: SocketAddr, state: State) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") && buf.len() < 16_384 {
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(chunk.get(..n).unwrap_or_default()),
        }
    }
    let request = String::from_utf8_lossy(&buf);
    let target = request.split(' ').nth(1).unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let (status, body) = match path {
        "/discovery" => ("200 OK", discovery(addr)),
        _ if state.down.load(Ordering::Relaxed) => ("503 Service Unavailable", String::new()),
        "/verify" => verify(query, &state.joins),
        _ => path
            .strip_prefix("/profile/")
            .map(|name| profile(name, &state.profiles))
            .or_else(|| {
                let id = path.strip_prefix("/session-profile/")?;
                Some(textures(id, &state.profiles))
            })
            .unwrap_or_else(not_found),
    };
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

fn discovery(addr: SocketAddr) -> String {
    serde_json::json!({
        "environment": "stub",
        "product": "minecraft",
        "discovery": {
            "session": { "endpoints": {
                "verify": { "uri": format!("http://{addr}/verify") },
                "getProfileById": {
                    "uri": format!("http://{addr}/session-profile/{{profileId}}"),
                },
            } },
            "profiles": { "endpoints": {
                "getByName": { "uri": format!("http://{addr}/profile/{{name}}") },
            } },
        },
    })
    .to_string()
}

fn verify(query: &str, joins: &Joins) -> (&'static str, String) {
    let param = |key: &str| {
        query
            .split('&')
            .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
            .unwrap_or_default()
            .to_owned()
    };
    let (name, server_id) = (param("username"), param("serverId"));
    let found = joins
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&(name.clone(), server_id))
        .copied();
    match found {
        Some(id) => (
            "200 OK",
            serde_json::json!({
                "id": id.simple().to_string(),
                "name": name,
                "properties": [{ "name": "textures", "value": "e30=", "signature": "c2ln" }],
            })
            .to_string(),
        ),
        None => ("204 No Content", String::new()),
    }
}

/// The profile of an ID, with the skin that every registered player has.
fn textures(id: &str, profiles: &Profiles) -> (&'static str, String) {
    let profiles = profiles.lock().unwrap_or_else(PoisonError::into_inner);
    profiles
        .values()
        .find(|(_, known)| known.simple().to_string() == id)
        .map_or_else(not_found, |(name, _)| {
            let body = serde_json::json!({
                "id": id,
                "name": name,
                "properties": [{ "name": "textures", "value": "e30=", "signature": "c2ln" }],
            });
            ("200 OK", body.to_string())
        })
}

fn not_found() -> (&'static str, String) {
    ("404 Not Found", String::new())
}

fn profile(name: &str, profiles: &Profiles) -> (&'static str, String) {
    let profiles = profiles.lock().unwrap_or_else(PoisonError::into_inner);
    profiles
        .get(&name.to_ascii_lowercase())
        .map_or_else(not_found, |(name, id)| {
            let body = serde_json::json!({ "id": id.simple().to_string(), "name": name });
            ("200 OK", body.to_string())
        })
}
