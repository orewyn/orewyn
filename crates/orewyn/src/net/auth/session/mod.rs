//! The Mojang session check: did this player join with this `serverId`?
//!
//! Since authlib 13 the session endpoints come from a discovery document,
//! so the client first reads `discovery.session.endpoints.verify.uri` from
//! the discovery URL, then asks that endpoint.

mod body;
mod lookup;
mod profile;
mod textures;

use std::time::Duration;

use tokio::sync::Mutex;

pub use profile::{Profile, ProfileProperty};

const VERIFY: &str = "/discovery/session/endpoints/verify/uri";

/// The discovery document of the production services.
pub const DEFAULT_DISCOVERY_URL: &str = "https://discovery.minecraftservices.com/minecraft/client";

/// Why the session check could not answer.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SessionError {
    /// The services are down, slow or gave an answer orewyn cannot read.
    #[error("the session service is unavailable: {0}")]
    Unavailable(String),
}

fn unavailable(e: impl std::fmt::Display) -> SessionError {
    SessionError::Unavailable(e.to_string())
}

/// A client of the session service, shared by every login.
#[derive(Debug)]
pub struct SessionService {
    http: reqwest::Client,
    discovery_url: String,
    /// The discovery document, once it is read.
    discovery: Mutex<Option<serde_json::Value>>,
}

impl SessionService {
    /// A client that reads the discovery document at `discovery_url` and
    /// gives each request at most `timeout`.
    ///
    /// # Errors
    ///
    /// Fails if the HTTP client cannot be built.
    pub fn new(discovery_url: &str, timeout: Duration) -> Result<Self, SessionError> {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .user_agent(concat!("orewyn/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(unavailable)?;
        Ok(Self {
            http,
            discovery_url: discovery_url.to_owned(),
            discovery: Mutex::new(None),
        })
    }

    /// Asks whether `name` joined with `server_id`. `Ok(None)` means no:
    /// the player is not who they say.
    ///
    /// # Errors
    ///
    /// Fails if the service cannot answer.
    pub async fn has_joined(
        &self,
        name: &str,
        server_id: &str,
    ) -> Result<Option<Profile>, SessionError> {
        let url = self.endpoint(VERIFY).await?;
        let response = self
            .http
            .get(&url)
            .query(&[("username", name), ("serverId", server_id)])
            .send()
            .await
            .map_err(unavailable)?;
        let status = response.status();
        if status.is_server_error() {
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

    /// The endpoint may have moved: the discovery document is read again
    /// next time.
    async fn forget_endpoints(&self) {
        *self.discovery.lock().await = None;
    }

    /// The address at `pointer` in the discovery document.
    async fn endpoint(&self, pointer: &str) -> Result<String, SessionError> {
        let mut cached = self.discovery.lock().await;
        let doc = match cached.take() {
            Some(doc) => doc,
            None => self.read_discovery().await?,
        };
        let url = cached
            .insert(doc)
            .pointer(pointer)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| unavailable(format!("the discovery document has no {pointer}")))?;
        if !body::keeps_tls(&self.discovery_url, url) {
            return Err(unavailable(
                "the discovery document names an endpoint that is not https",
            ));
        }
        Ok(url.to_owned())
    }

    async fn read_discovery(&self) -> Result<serde_json::Value, SessionError> {
        let response = self
            .http
            .get(&self.discovery_url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(unavailable)?;
        serde_json::from_str(&body::text(response).await?).map_err(unavailable)
    }
}
