//! The vanilla Minecraft Server Management Protocol: JSON-RPC 2.0 over
//! WebSocket ([ADR-0253](../../../../docs/adr/ADR-0253-the-management-protocol.md)).

mod backups;
mod connection;
mod control;
mod dispatch;
#[cfg(any(test, feature = "fuzz"))]
pub(in crate::instance) mod fuzz;
mod handshake;
mod lists;
mod log;
#[macro_use]
mod method;
mod methods;
mod notifications;
mod params;
mod plugins;
mod pregeneration;
mod rules;
mod schema;
mod served;
mod server;
mod settings;
mod tls;

use crate::instance::admin::accept;
use std::ffi::OsString;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use crate::clock::Clock;
use crate::config::{ManagementSettings, SECRET_LENGTH, is_management_secret};
use crate::model::EdgeLink;
use crate::model::access::Access;
use anyhow::Context as _;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::instance::guard::Guard;
use crate::instance::logging::follow::Follow;
use crate::net::places::{Place, Places};
pub(crate) use control::Control;
use handshake::{Refusal, Rules};

/// Wins over `management.secret` and `management.secret-file`.
const SECRET_VARIABLE: &str = "OREWYN_MANAGEMENT_SECRET";
/// Most management clients at once.
const MAX_CONNECTIONS: usize = 16;
/// Most connections at once that have not shown the secret yet, so that they
/// take no place of a client.
const MAX_HANDSHAKES: usize = 64;
/// Most of them from one address, an IPv6 `/64` counted as one
/// ([ADR-0349](../../../../docs/adr/ADR-0349-one-address-has-a-share-of-the-pending-places.md)).
const MAX_HANDSHAKES_PER_ADDRESS: usize = 8;
/// Largest message of a client, as in vanilla.
const MAX_MESSAGE: usize = 65_536;
/// Time for TLS and the WebSocket handshake, as in vanilla.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// The ways into the instance that a client uses.
#[derive(Clone)]
pub(crate) struct Links {
    pub(crate) kernel: EdgeLink,
    /// The lists, their notices and the plugins.
    pub(crate) access: Arc<Access>,
    pub(crate) control: Arc<Control>,
    /// Whether players connect to this instance. A game instance has its
    /// players through a proxy, which holds the server list and their views.
    pub(crate) front: bool,
    /// The log, as this client follows it; each connection sets its own.
    pub(crate) follow: Follow,
}

/// What the listener needs, read before it starts.
pub(crate) struct Management {
    rules: Rules,
    tls: Option<TlsAcceptor>,
    guard: Guard,
    /// Seconds between two status heartbeats at the start.
    pub(crate) heartbeat: i32,
}

/// The secret: the environment, the config or the file, in that order.
fn secret(variable: Option<OsString>, config: &ManagementSettings) -> anyhow::Result<String> {
    let (secret, from) = if let Some(value) = variable {
        (
            value.to_string_lossy().into_owned(),
            SECRET_VARIABLE.to_owned(),
        )
    } else if let Some(secret) = &config.secret {
        (secret.clone(), "management.secret".to_owned())
    } else if let Some(file) = &config.secret_file {
        let from = file.display().to_string();
        let text = std::fs::read_to_string(file)
            .with_context(|| format!("reading the management secret from {from}"))?;
        (text.trim().to_owned(), from)
    } else {
        anyhow::bail!(
            "the management protocol is on and has no secret: set {SECRET_VARIABLE}, \
             management.secret or management.secret-file to {SECRET_LENGTH} letters and digits"
        );
    };
    anyhow::ensure!(
        is_management_secret(&secret),
        "the management secret in {from} is not {SECRET_LENGTH} letters and digits"
    );
    Ok(secret)
}

impl Management {
    pub(crate) const fn encrypted(&self) -> bool {
        self.tls.is_some()
    }

    /// Reads the secret and the certificate, so that a wrong one stops the start.
    pub(crate) fn load(config: &ManagementSettings, clock: Arc<dyn Clock>) -> anyhow::Result<Self> {
        let secret = secret(std::env::var_os(SECRET_VARIABLE), config)?;
        crate::instance::redact::protect(&secret);
        Ok(Self {
            rules: Rules {
                secret,
                allowed_origins: config.allowed_origins.clone(),
            },
            tls: config.tls.as_ref().map(tls::acceptor).transpose()?,
            guard: Guard::new(clock),
            heartbeat: config.status_heartbeat_interval,
        })
    }

    async fn client(
        &self,
        stream: TcpStream,
        address: IpAddr,
        links: Links,
        stop: CancellationToken,
        clients: Arc<Semaphore>,
        handshake: Place,
    ) {
        let open = async {
            match &self.tls {
                Some(tls) => {
                    let stream = tls.accept(stream).await?;
                    self.websocket(stream, address)
                        .await
                        .map(|s| Client::Tls(Box::new(s)))
                }
                None => self
                    .websocket(stream, address)
                    .await
                    .map(|s| Client::Plain(Box::new(s))),
            }
        };
        let opened = tokio::select! {
            r = tokio::time::timeout(HANDSHAKE_TIMEOUT, open) => r,
            () = stop.cancelled() => return,
        };
        drop(handshake);
        // A full house closes the newcomer.
        let Ok(_place) = clients.try_acquire_owned() else {
            return;
        };
        match opened {
            Ok(Ok(Client::Plain(socket))) => connection::serve(*socket, links, stop).await,
            Ok(Ok(Client::Tls(socket))) => connection::serve(*socket, links, stop).await,
            Ok(Err(e)) => tracing::debug!(exception.message = %e, "management handshake failed"),
            Err(_) => tracing::debug!("management handshake took too long"),
        }
    }

    async fn websocket<S>(&self, stream: S, address: IpAddr) -> std::io::Result<WebSocketStream<S>>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        let config = WebSocketConfig::default()
            .max_message_size(Some(MAX_MESSAGE))
            .max_frame_size(Some(MAX_MESSAGE));
        let mut refused = None;
        let check = |request: &Request, response: Response| {
            // Other connections of this address may have failed meanwhile.
            let locked = self.guard.locked(address);
            self.rules.answer(request, response, locked, &mut refused)
        };
        let socket =
            tokio_tungstenite::accept_hdr_async_with_config(stream, check, Some(config)).await;
        if let Some(why) = refused {
            // Loopback is never locked out, so only its first guesses are loud.
            // It is not slowed: nobody guesses the 40 characters of the secret.
            if why == Refusal::InvalidKey && self.guard.failed(address).is_zero() {
                tracing::warn!(
                    network.peer.address = %address,
                    "management client with a wrong secret refused"
                );
            } else {
                tracing::debug!(
                    network.peer.address = %address,
                    exception.message = ?why,
                    "management client refused"
                );
            }
        } else if socket.is_ok() {
            self.guard.passed(address);
        }
        socket.map_err(std::io::Error::other)
    }
}

enum Client {
    Plain(Box<WebSocketStream<TcpStream>>),
    Tls(Box<WebSocketStream<tokio_rustls::server::TlsStream<TcpStream>>>),
}

/// Accepts management clients on `listener` until `stop` is cancelled.
pub(crate) async fn serve(
    listener: TcpListener,
    management: Management,
    links: Links,
    stop: CancellationToken,
    tasks: TaskTracker,
) {
    let management = Arc::new(management);
    let (control, notices) = (Arc::clone(&links.control), links.access.notices().clone());
    let until = stop.clone();
    tasks.spawn(async move { control.run(notices, until).await });
    let clients = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let handshakes = Places::new(MAX_HANDSHAKES, MAX_HANDSHAKES_PER_ADDRESS);
    while let Some((stream, peer)) = accept(&listener, &stop).await {
        if management.guard.locked(peer.ip()) {
            continue;
        }
        let Some(handshake) = handshakes.take(peer.ip()) else {
            continue;
        };
        let (management, links, stop) = (Arc::clone(&management), links.clone(), stop.clone());
        let clients = Arc::clone(&clients);
        tasks.spawn(async move {
            management
                .client(stream, peer.ip(), links, stop, clients, handshake)
                .await;
        });
    }
}
