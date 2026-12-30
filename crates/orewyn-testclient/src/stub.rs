//! A local stand-in for the Minecraft services: the discovery document, the
//! session check and the profile lookups by name and by ID, over plain HTTP.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::protocol::Uuid;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::signed::{PlayerKey, ServiceKey};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// Who joined, and from where if the test says.
#[derive(Clone, Copy)]
struct Joined {
    id: Uuid,
    from: Option<IpAddr>,
}

struct State {
    joins: Mutex<BTreeMap<(String, String), Joined>>,
    /// The players the stub knows, by their name in lower case.
    profiles: Mutex<BTreeMap<String, (String, Uuid)>>,
    down: AtomicBool,
    /// How long the public keys take, in milliseconds.
    keys_delay: AtomicU64,
    /// The key that signs the chat keys of players.
    services: ServiceKey,
}

fn locked<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The stub. It answers until dropped.
pub struct StubSessionService {
    addr: SocketAddr,
    state: Arc<State>,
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
        let state = Arc::new(State {
            services: ServiceKey::generate().map_err(std::io::Error::other)?,
            joins: Mutex::default(),
            profiles: Mutex::default(),
            down: AtomicBool::default(),
            keys_delay: AtomicU64::default(),
        });
        let shared = Arc::clone(&state);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(stream, addr, Arc::clone(&shared)));
            }
        });
        Ok(Self { addr, state, task })
    }

    /// Adds a player whom the lookup by name finds.
    pub fn register(&self, name: &str, id: Uuid) {
        locked(&self.state.profiles).insert(name.to_ascii_lowercase(), (name.to_owned(), id));
    }

    /// The URL to put in `services-discovery-url`.
    #[must_use]
    pub fn discovery_url(&self) -> String {
        format!("http://{}/discovery", self.addr)
    }

    /// Records that `name` joined with `server_id`, as the session service
    /// does when a vanilla client calls `join`.
    pub fn join(&self, name: &str, server_id: &str, id: Uuid) {
        self.record(name, server_id, Joined { id, from: None });
    }

    /// The same, from `address`: a session check that names another address
    /// then finds nobody.
    pub fn join_from(&self, name: &str, server_id: &str, id: Uuid, address: IpAddr) {
        let from = Some(address);
        self.record(name, server_id, Joined { id, from });
    }

    fn record(&self, name: &str, server_id: &str, joined: Joined) {
        locked(&self.state.joins).insert((name.to_owned(), server_id.to_owned()), joined);
    }

    /// A chat key pair for `player` that the services signed until
    /// `expires_at`, in milliseconds since 1970.
    ///
    /// # Errors
    ///
    /// Fails if no key can be made.
    pub fn player_key(&self, player: Uuid, expires_at: i64) -> Result<PlayerKey, ClientError> {
        PlayerKey::signed_by(&self.state.services, player, expires_at)
    }

    /// Answers for the public keys only after `delay`, as slow services do.
    pub fn delay_keys(&self, delay: Duration) {
        let millis = u64::try_from(delay.as_millis()).unwrap_or(u64::MAX);
        self.state.keys_delay.store(millis, Ordering::Relaxed);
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

async fn answer(mut stream: TcpStream, addr: SocketAddr, state: Arc<State>) {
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
        "/verify" => verify(query, &state),
        "/player-keys" => {
            let delay = state.keys_delay.load(Ordering::Relaxed);
            orewyn_model::clock::sleep(Duration::from_millis(delay)).await;
            ("200 OK", state.services.public_keys())
        }
        _ => path
            .strip_prefix("/profile/")
            .map(|name| profile(name, &state))
            .or_else(|| {
                let id = path.strip_prefix("/session-profile/")?;
                Some(textures(id, &state))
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
            "authentication": { "endpoints": {
                "getPublicKeys": { "uri": format!("http://{addr}/player-keys") },
            } },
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

fn verify(query: &str, state: &State) -> (&'static str, String) {
    let param = |key: &str| {
        query
            .split('&')
            .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
            .unwrap_or_default()
            .to_owned()
    };
    let (name, server_id) = (param("username"), param("serverId"));
    let found = locked(&state.joins)
        .get(&(name.clone(), server_id))
        .copied();
    let asked: Option<IpAddr> = param("ip").parse().ok();
    let found = found.filter(|joined| {
        let elsewhere = joined.from.zip(asked);
        elsewhere.is_none_or(|(from, asked)| from == asked)
    });
    let found = found.map(|joined| joined.id);
    match found {
        Some(id) => signed(&id.simple().to_string(), &name),
        None => ("204 No Content", String::new()),
    }
}

/// A profile with the skin that every registered player has.
fn signed(id: &str, name: &str) -> (&'static str, String) {
    let body = serde_json::json!({
        "id": id,
        "name": name,
        "properties": [{ "name": "textures", "value": "e30=", "signature": "c2ln" }],
    });
    ("200 OK", body.to_string())
}

/// The profile of an ID.
fn textures(id: &str, state: &State) -> (&'static str, String) {
    locked(&state.profiles)
        .values()
        .find(|(_, known)| known.simple().to_string() == id)
        .map_or_else(not_found, |(name, _)| signed(id, name))
}

fn not_found() -> (&'static str, String) {
    ("404 Not Found", String::new())
}

fn profile(name: &str, state: &State) -> (&'static str, String) {
    locked(&state.profiles)
        .get(&name.to_ascii_lowercase())
        .map_or_else(not_found, |(name, id)| {
            let body = serde_json::json!({ "id": id.simple().to_string(), "name": name });
            ("200 OK", body.to_string())
        })
}
