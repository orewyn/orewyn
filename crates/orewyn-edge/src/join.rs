//! What the instance shows a player in configuration: the server links,
//! the code of conduct
//! ([ADR-0335](../../../docs/adr/ADR-0335-server-links-and-code-of-conduct.md))
//! and the resource pack
//! ([ADR-0305](../../../docs/adr/ADR-0305-the-resource-pack-of-an-instance.md)).

use std::collections::BTreeMap;
use std::time::Duration;

use crate::net::auth::name_uuid;
use crate::protocol::{BoundedString, TextComponent};
use uuid::Uuid;

use crate::edge::error::EdgeError;

/// The language whose text a player without their own gets.
const FALLBACK: &str = "en_us";

/// The code of conduct in every language it is written in.
#[derive(Debug, Clone)]
pub struct CodeOfConduct {
    /// Never empty.
    texts: BTreeMap<String, BoundedString<32_767>>,
    /// How long a player has to accept.
    pub(crate) timeout: Duration,
}

impl CodeOfConduct {
    /// The texts by language, such as `en_us`.
    ///
    /// # Errors
    ///
    /// Fails without a text, or with one that is too long for the client.
    pub fn new(
        texts: impl IntoIterator<Item = (String, String)>,
        timeout: Duration,
    ) -> Result<Self, EdgeError> {
        let texts = texts
            .into_iter()
            .map(|(language, text)| match BoundedString::new(text) {
                Ok(text) => Ok((language.to_lowercase(), text)),
                Err(e) => Err(EdgeError::Setup(format!(
                    "the code of conduct in {language}: {e}"
                ))),
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        if texts.is_empty() {
            return Err(EdgeError::Setup("the code of conduct has no text".into()));
        }
        Ok(Self { texts, timeout })
    }

    /// The text for a client set to `locale`, as vanilla picks it.
    pub(crate) fn text(&self, locale: &str) -> Option<&BoundedString<32_767>> {
        self.texts
            .get(&locale.to_lowercase())
            .or_else(|| self.texts.get(FALLBACK))
            .or_else(|| self.texts.values().next())
    }
}

/// The resource pack that every player is offered.
#[derive(Debug, Clone)]
pub struct ResourcePack {
    pub(crate) id: Uuid,
    pub(crate) url: BoundedString<32_767>,
    pub(crate) hash: BoundedString<40>,
    pub(crate) required: bool,
    pub(crate) prompt: Option<TextComponent>,
    /// How long a player has to answer, download and load it.
    pub(crate) timeout: Duration,
}

impl ResourcePack {
    /// The pack at `url` with the SHA-1 `hash`. Without an `id` it gets the one
    /// that vanilla derives from the URL.
    ///
    /// # Errors
    ///
    /// Fails if the URL or the hash is too long for the client.
    pub fn new(
        url: &str,
        hash: &str,
        id: Option<Uuid>,
        timeout: Duration,
    ) -> Result<Self, EdgeError> {
        let refused = |e| EdgeError::Setup(format!("the resource pack: {e}"));
        Ok(Self {
            id: id.unwrap_or_else(|| name_uuid(url)),
            url: BoundedString::new(url.to_owned()).map_err(refused)?,
            hash: BoundedString::new(hash.to_owned()).map_err(refused)?,
            required: false,
            prompt: None,
            timeout,
        })
    }

    /// Disconnects a player who declines the pack.
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// The text the client shows when it asks the player.
    #[must_use]
    pub fn prompt(mut self, prompt: Option<&str>) -> Self {
        self.prompt = prompt.map(TextComponent::plain);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(of: &[&str]) -> CodeOfConduct {
        let of = of.iter().map(|l| ((*l).to_owned(), format!("text {l}")));
        CodeOfConduct::new(of, Duration::from_secs(1)).unwrap()
    }

    #[test]
    fn a_player_gets_their_language_then_english_then_the_first() {
        let all = texts(&["de_de", "en_us", "fr_fr"]);
        let of = |c: &CodeOfConduct, l: &str| c.text(l).map(|t| t.as_str().to_owned());
        assert_eq!(of(&all, "FR_FR").as_deref(), Some("text fr_fr"));
        assert_eq!(of(&all, "es_es").as_deref(), Some("text en_us"));
        assert_eq!(
            of(&texts(&["fr_fr", "de_de"]), "").as_deref(),
            Some("text de_de")
        );
    }
}
