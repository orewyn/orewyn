//! The profile service: who has a name.

use serde::Deserialize;
use uuid::Uuid;

use super::{SessionError, SessionService, body, failed, unavailable};

const BY_NAME: &str = "/discovery/profiles/endpoints/getByName/uri";

#[derive(Deserialize)]
struct Named {
    id: Uuid,
    name: String,
}

/// Who the answer of a lookup by name says has it.
pub(super) fn named(text: &str) -> Result<(Uuid, String), SessionError> {
    let named: Named = serde_json::from_str(text).map_err(unavailable)?;
    Ok((named.id, named.name))
}

impl SessionService {
    /// The ID of the player with this name, and the name as their profile
    /// writes it; `None` when nobody has it. The name must be one that
    /// Mojang gives out, because it goes into the path of the request.
    ///
    /// # Errors
    ///
    /// Fails if the service cannot answer.
    pub async fn by_name(&self, name: &str) -> Result<Option<(Uuid, String)>, SessionError> {
        let url = self.endpoint(BY_NAME).await?.replace("{name}", name);
        let response = self.http.get(&url).send().await.map_err(failed)?;
        match response.status().as_u16() {
            200 => named(&body::text(response).await?).map(Some),
            204 | 404 => Ok(None),
            status => {
                if status >= 500 {
                    self.forget_endpoints().await;
                }
                Err(unavailable(format!("status {status}")))
            }
        }
    }
}
