//! The Mojang session check: did this player join with this `serverId`?
//!
//! Since authlib 13 the session endpoints come from a discovery document,
//! so the client first reads `discovery.session.endpoints.verify.uri` from
//! the discovery URL, then asks that endpoint.

#[cfg(any(test, feature = "fuzz"))]
mod arbitrary;
mod body;
mod keys;
mod lookup;
mod profile;
mod textures;

use orewyn_model::clock::Clock;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;

use crate::secret::Secret;
use crate::telemetry::spans;
use crate::telemetry::{HttpResult, Instruments};
#[cfg(any(test, feature = "fuzz"))]
pub use arbitrary::read_answers;
pub use keys::ServiceKeys;
pub use profile::{Profile, ProfileProperty};
use tracing::Instrument as _;
use tracing::field::Empty;

const VERIFY: &str = "/discovery/session/endpoints/verify/uri";

/// Why the session check could not answer.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SessionError {
    /// The services are down, slow or gave an answer Orewyn cannot read.
    #[error("the session service is unavailable: {0}")]
    Unavailable(String),
}

fn unavailable(e: impl std::fmt::Display) -> SessionError {
    SessionError::Unavailable(e.to_string())
}

/// A failed request, without its URL: it names the player and the server ID,
/// and a custom discovery URL can hold a credential.
fn failed(e: reqwest::Error) -> SessionError {
    unavailable(e.without_url())
}

/// `address` as vanilla sends it, which is Java's `getHostAddress`: an IPv4
/// address on an IPv6 socket is IPv4, and an IPv6 address has all its groups.
fn as_vanilla_writes(address: IpAddr) -> String {
    match address.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => v6.segments().map(|group| format!("{group:x}")).join(":"),
    }
}

/// A client of the session service, shared by every login.
#[derive(Debug)]
pub struct SessionService {
    http: reqwest::Client,
    instruments: Instruments,
    clock: Arc<dyn Clock>,
    discovery_url: Secret,
    /// Whether the session check names the address of the player.
    check_address: bool,
    /// The discovery document, once it is read.
    discovery: Mutex<Option<serde_json::Value>>,
}

impl SessionService {
    /// A client that reads the discovery document at `discovery_url` and
    /// gives each request at most `timeout`, and reads the time from `clock`.
    ///
    /// # Errors
    ///
    /// Fails if the HTTP client cannot be built.
    pub fn new(
        discovery_url: &str,
        timeout: Duration,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, SessionError> {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            // A redirect could leave TLS, or take the request to a host that
            // the discovery document does not name.
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("orewyn/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(failed)?;
        Ok(Self {
            http,
            instruments: Instruments::default(),
            clock,
            discovery_url: discovery_url.into(),
            check_address: false,
            discovery: Mutex::new(None),
        })
    }

    /// The same client, which records its requests with `instruments`.
    #[must_use]
    pub fn measured(self, instruments: Instruments) -> Self {
        Self {
            instruments,
            ..self
        }
    }

    /// The same client, which with `on` tells the service the address that a
    /// player connects from, as vanilla's `prevent-proxy-connections` does: a
    /// player who joined from another address is then not who they say.
    #[must_use]
    pub fn checking_addresses(self, on: bool) -> Self {
        Self {
            check_address: on,
            ..self
        }
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> reqwest::Result<reqwest::Response> {
        let (client, request) = request.build_split();
        let request = request?;
        let url = request.url();
        let server = (
            url.host_str().unwrap_or_default().to_owned(),
            url.port_or_known_default().unwrap_or_default(),
        );
        let method = request.method().clone();
        let started = self.clock.now();
        let span = tracing::info_span!(
            "http.client.request",
            otel.name = %method,
            otel.kind = "client",
            http.request.method = %method,
            url.path = url.path(),
            server.address = server.0,
            server.port = server.1,
            http.response.status_code = Empty,
            error.type = Empty,
            otel.status_code = Empty,
        );
        let answer = client.execute(request).instrument(span.clone()).await;
        let result = match &answer {
            Ok(response) => HttpResult::Status(response.status().as_u16()),
            Err(e) if e.is_timeout() => HttpResult::Failed("timeout"),
            Err(e) if e.is_connect() => HttpResult::Failed("connect"),
            Err(_) => HttpResult::Failed("_OTHER"),
        };
        match result {
            HttpResult::Status(status) => {
                span.record("http.response.status_code", status);
            }
            HttpResult::Failed(class) => spans::failed(&span, Some(class)),
        }
        let server = (server.0.as_str(), server.1);
        self.instruments
            .http_client(self.clock.since(started), method.as_str(), server, result);
        answer
    }

    /// Asks whether `name`, who connects from `address`, joined with
    /// `server_id`. `Ok(None)` means no: the player is not who they say.
    ///
    /// # Errors
    ///
    /// Fails if the service cannot answer.
    pub async fn has_joined(
        &self,
        name: &str,
        server_id: &str,
        address: IpAddr,
    ) -> Result<Option<Profile>, SessionError> {
        let url = self.endpoint(VERIFY).await?;
        let mut asked = self
            .http
            .get(&url)
            .query(&[("username", name), ("serverId", server_id)]);
        if self.check_address {
            asked = asked.query(&[("ip", as_vanilla_writes(address))]);
        }
        let response = self.send(asked).await.map_err(failed)?;
        let status = response.status();
        // Only a redirect that nobody follows: the endpoint has moved.
        if status.is_server_error() || status.is_redirection() {
            self.forget_endpoints().await;
            return Err(unavailable(format!("status {status}")));
        }
        if !status.is_success() {
            return Ok(None);
        }
        let body = body::text(response).await?;
        if body.trim().is_empty() {
            return Ok(None);
        }
        Profile::from_json(name, &body)
            .map(Some)
            .map_err(unavailable)
    }

    /// The answer to a question about one player: `None` when nobody has
    /// what was asked for.
    async fn found(&self, response: reqwest::Response) -> Result<Option<String>, SessionError> {
        match response.status().as_u16() {
            200 => body::text(response).await.map(Some),
            204 | 404 => Ok(None),
            status => {
                if status >= 500 {
                    self.forget_endpoints().await;
                }
                Err(unavailable(format!("status {status}")))
            }
        }
    }

    /// The endpoint may have moved: the discovery document is read again
    /// next time.
    async fn forget_endpoints(&self) {
        *self.discovery.lock().await = None;
    }

    /// The address at `pointer` in the discovery document. A document is
    /// kept only while it answers: a bad one is read again next time.
    async fn endpoint(&self, pointer: &str) -> Result<String, SessionError> {
        let mut cached = self.discovery.lock().await;
        let doc = match cached.take() {
            Some(doc) => doc,
            None => self.read_discovery().await?,
        };
        let url = body::endpoint_in(&self.discovery_url, &doc, pointer)?;
        *cached = Some(doc);
        Ok(url)
    }

    async fn read_discovery(&self) -> Result<serde_json::Value, SessionError> {
        let response = self
            .send(self.http.get(&*self.discovery_url))
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(failed)?;
        body::document(&body::text(response).await?)
    }
}
