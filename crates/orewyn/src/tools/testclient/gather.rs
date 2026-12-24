//! Everything that a client sees in a length of time.

use std::time::Duration;

use crate::net::NetError;

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::world::Seen;

impl TestClient {
    /// Every thing seen within `time`, in order. A connection that closes after something was
    /// seen ends the wait, and the next call fails.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn seen_for(&mut self, time: Duration) -> Result<Vec<Seen>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut out = Vec::new();
        while let Some(left) = deadline.checked_duration_since(tokio::time::Instant::now()) {
            match self.next_seen(left).await {
                Ok(Some(s)) => out.push(s),
                Ok(None) => break,
                Err(ClientError::Net(NetError::Closed)) if !out.is_empty() => break,
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
}
