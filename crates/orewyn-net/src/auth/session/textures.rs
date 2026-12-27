//! The session service: the profile and signed textures of a player's ID.

use uuid::Uuid;

use super::{Profile, SessionError, SessionService, body, failed, unavailable};

const BY_ID: &str = "/discovery/session/endpoints/getProfileById/uri";

impl SessionService {
    /// The profile of the player with this ID, with signed properties; `None` when nobody
    /// has it.
    ///
    /// # Errors
    ///
    /// Fails if the service cannot answer.
    pub async fn by_id(&self, id: Uuid) -> Result<Option<Profile>, SessionError> {
        let url = self.endpoint(BY_ID).await?;
        let url = url.replace("{profileId}", &id.simple().to_string());
        let response = self
            .http
            .get(&url)
            .query(&[("unsigned", "false")])
            .send()
            .await
            .map_err(failed)?;
        match response.status().as_u16() {
            200 => Profile::named_from_json(&body::text(response).await?)
                .map(Some)
                .map_err(unavailable),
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
