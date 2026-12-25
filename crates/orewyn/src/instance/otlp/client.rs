//! The HTTP client of the exporters.

use std::time::Duration;

use async_trait::async_trait;
use opentelemetry_http::{Bytes, HttpClient, HttpError, Request, Response};
use tokio::runtime::Handle;

/// Longer, and the next push is late.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Sends on the runtime of the instance. The SDK exports from a thread of its
/// own, where the asynchronous client does not work.
#[derive(Debug)]
pub(super) struct Client {
    http: reqwest::Client,
    runtime: Handle,
}

impl Client {
    /// A client for exporters that are built on the runtime.
    pub(super) fn new() -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            // A collector does not move, and the headers hold credentials.
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(concat!("orewyn/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            http,
            runtime: Handle::current(),
        })
    }
}

#[async_trait]
impl HttpClient for Client {
    async fn send_bytes(&self, request: Request<Bytes>) -> Result<Response<Bytes>, HttpError> {
        let http = self.http.clone();
        self.runtime
            .spawn(async move { http.send_bytes(request).await })
            .await?
    }
}
