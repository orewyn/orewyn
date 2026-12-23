//! The Mojang session check: did this player join with this `serverId`?
//!
//! Since authlib 13 the session endpoints come from a discovery document,
//! so the client first reads `discovery.session.endpoints.verify.uri` from
//! the discovery URL, then asks that endpoint.

mod body;
mod profile;

use std::time::Duration;

use tokio::sync::Mutex;

pub use profile::{Profile, ProfileProperty};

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
pub struct SessionService {
    http: reqwest::Client,
    discovery_url: String,
    verify_url: Mutex<Option<String>>,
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
            verify_url: Mutex::new(None),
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
        let url = self.verify_url().await?;
        let response = self
            .http
            .get(&url)
            .query(&[("username", name), ("serverId", server_id)])
            .send()
            .await
            .map_err(unavailable)?;
        let status = response.status();
        if status.is_server_error() {
            // The endpoint may have moved: read the discovery document again next time.
            *self.verify_url.lock().await = None;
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

    async fn verify_url(&self) -> Result<String, SessionError> {
        let mut cached = self.verify_url.lock().await;
        if let Some(url) = cached.as_ref() {
            return Ok(url.clone());
        }
        let response = self
            .http
            .get(&self.discovery_url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(unavailable)?;
        let doc: serde_json::Value =
            serde_json::from_str(&body::text(response).await?).map_err(unavailable)?;
        let url = doc
            .pointer("/discovery/session/endpoints/verify/uri")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| unavailable("the discovery document has no session verify endpoint"))?
            .to_owned();
        if !body::keeps_tls(&self.discovery_url, &url) {
            return Err(unavailable(
                "the discovery document names a session verify endpoint that is not https",
            ));
        }
        *cached = Some(url.clone());
        Ok(url)
    }
}
