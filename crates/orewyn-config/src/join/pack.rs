//! The `[join.resource-pack]` table: the resource pack that every player is
//! offered
//! ([ADR-0305](../../../../docs/adr/ADR-0305-the-resource-pack-of-an-instance.md)).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::config::Key;
use crate::config::settings::{ConfigError, value};

/// The most bytes of the prompt.
const MAX_PROMPT: usize = 32_767;

/// The `[join.resource-pack]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct PackFile {
    /// Where the client downloads the pack; empty offers none.
    pub url: String,
    /// SHA-1 of the file.
    pub sha1: String,
    /// UUID of the pack; empty derives it from the URL.
    pub id: String,
    /// Shown when the client asks the player.
    pub prompt: String,
    /// Disconnect a player who declines.
    pub required: bool,
    /// Milliseconds a player has to answer, download and load it.
    pub timeout_ms: u64,
}

impl Default for PackFile {
    fn default() -> Self {
        Self {
            url: String::new(),
            sha1: String::new(),
            id: String::new(),
            prompt: String::new(),
            required: false,
            timeout_ms: 300_000,
        }
    }
}

/// The resource pack that players are offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackSettings {
    /// An `https` URL.
    pub url: String,
    /// 40 lower-case hex digits.
    pub sha1: String,
    /// The ID as written, if it is.
    pub id: Option<Uuid>,
    /// The prompt, if there is one.
    pub prompt: Option<String>,
    /// Disconnect a player who declines.
    pub required: bool,
    /// How long a player has to answer, download and load it.
    pub timeout: Duration,
}

/// Whether a client may be sent to this URL for a pack.
///
/// # Errors
///
/// Says why the URL cannot be sent.
pub fn check_url(url: &str) -> Result<(), String> {
    if url.starts_with("https://") && super::is_web_url(url) {
        return Ok(());
    }
    Err(format!(
        "needs an https URL of at most {} bytes",
        super::MAX_URL
    ))
}

/// Whether this can be the SHA-1 of a pack.
///
/// # Errors
///
/// Says why the text is no SHA-1.
pub fn check_sha1(sha1: &str) -> Result<(), String> {
    if sha1.len() == 40 && sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(());
    }
    Err("needs the SHA-1 of the pack, 40 hex digits".to_owned())
}

pub(super) fn settings(f: &PackFile) -> Result<Option<PackSettings>, ConfigError> {
    if f.timeout_ms == 0 {
        return Err(value("join.resource-pack.timeout-ms", "must be at least 1"));
    }
    if f.url.is_empty() {
        if f.required {
            return Err(value(
                "join.resource-pack.required",
                "there is no pack to require: set join.resource-pack.url",
            ));
        }
        return Ok(None);
    }
    check_url(&f.url).map_err(|why| value("join.resource-pack.url", why))?;
    check_sha1(&f.sha1).map_err(|why| value("join.resource-pack.sha1", why))?;
    if f.prompt.len() > MAX_PROMPT {
        return Err(value(
            "join.resource-pack.prompt",
            format!("at most {MAX_PROMPT} bytes"),
        ));
    }
    let id = (!f.id.is_empty())
        .then(|| Uuid::parse_str(&f.id))
        .transpose()
        .map_err(|e| value("join.resource-pack.id", e.to_string()))?;
    Ok(Some(PackSettings {
        url: f.url.clone(),
        sha1: f.sha1.to_ascii_lowercase(),
        id,
        prompt: (!f.prompt.is_empty()).then(|| f.prompt.clone()),
        required: f.required,
        timeout: Duration::from_millis(f.timeout_ms),
    }))
}

/// The keys of the table, a group of [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "join.resource-pack.url",
        doc: "The `https` URL of a resource pack that every player is offered before they play (vanilla's `resource-pack`). Empty offers none. The client, not the instance, downloads it.",
    },
    Key {
        name: "join.resource-pack.sha1",
        doc: "SHA-1 of the pack file, 40 hex digits (vanilla's `resource-pack-sha1`). Needed with a URL: the client checks the download against it.",
    },
    Key {
        name: "join.resource-pack.id",
        doc: "UUID of the pack (vanilla's `resource-pack-id`). Empty derives it from the URL, as vanilla does.",
    },
    Key {
        name: "join.resource-pack.prompt",
        doc: "Plain text that the client shows when it asks the player about the pack (vanilla's `resource-pack-prompt`).",
    },
    Key {
        name: "join.resource-pack.required",
        doc: "Disconnect a player who declines the pack (vanilla's `require-resource-pack`).",
    },
    Key {
        name: "join.resource-pack.timeout-ms",
        doc: "Milliseconds a player has to answer, download and load the pack. This time does not count against `pre-play-timeout-ms`.",
    },
];

#[cfg(test)]
mod tests {
    use crate::config::Config;

    const SHA1: &str = "DA39A3EE5E6B4B0D3255BFEF95601890AFD80709";

    fn pack(keys: &str) -> Result<Config, crate::config::ConfigError> {
        Config::from_toml(&format!("[join.resource-pack]\n{keys}"))
    }

    #[test]
    fn a_pack_needs_an_https_url_and_its_hash() {
        let url = "url = \"https://example.com/p.zip\"";
        let ok = pack(&format!("{url}\nsha1 = \"{SHA1}\"")).unwrap();
        let set = ok.join.resource_pack.unwrap();
        assert_eq!(set.sha1, SHA1.to_ascii_lowercase());
        assert_eq!((set.id, set.prompt, set.required), (None, None, false));
        assert!(pack("").unwrap().join.resource_pack.is_none());
        for bad in [
            url.to_owned(),
            format!("{url}\nsha1 = \"abc\""),
            format!("url = \"http://example.com/p.zip\"\nsha1 = \"{SHA1}\""),
            format!("url = \"https://\"\nsha1 = \"{SHA1}\""),
            format!("{url}\nsha1 = \"{SHA1}\"\nid = \"one\""),
            "required = true".to_owned(),
            "timeout-ms = 0".to_owned(),
        ] {
            assert!(pack(&bad).is_err(), "{bad}");
        }
    }
}
