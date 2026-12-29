//! What the client says about itself.

use crate::protocol::generated::types::ResourcePackAction;
#[cfg(doc)]
use crate::tools::testclient::client::TestClient;

/// What the client says about itself in configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    /// Sent on `minecraft:brand`.
    pub brand: String,
    /// The language of the client settings.
    pub locale: String,
    /// Sent on `minecraft:register` when not empty.
    pub channels: Vec<String>,
    /// Whether the player accepts the code of conduct at once.
    pub accepts_code_of_conduct: bool,
    /// What the client says about an offered resource pack, in order. With
    /// none, it stays silent until [`TestClient::answer_resource_pack`].
    pub resource_pack_answers: Vec<ResourcePackAction>,
}

impl Default for Hello {
    /// A vanilla client in American English.
    fn default() -> Self {
        Self {
            brand: "vanilla".to_owned(),
            locale: "en_us".to_owned(),
            channels: Vec::new(),
            accepts_code_of_conduct: true,
            resource_pack_answers: vec![
                ResourcePackAction::Accepted,
                ResourcePackAction::Downloaded,
                ResourcePackAction::SuccessfullyLoaded,
            ],
        }
    }
}
