//! The `[join]` table: the server links of the pause menu and the code of
//! conduct that a player accepts
//! ([ADR-0335](../../../docs/adr/ADR-0335-server-links-and-code-of-conduct.md)).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

mod pack;

pub(crate) use pack::KEYS as PACK_KEYS;
pub use pack::{PackFile, PackSettings};
pub use pack::{check_sha1 as check_pack_sha1, check_url as check_pack_url};

use crate::config::Key;
use crate::config::settings::{ConfigError, value};

/// The most server links.
const MAX_LINKS: usize = 32;
/// The most characters of a link's label.
const MAX_LABEL: usize = 128;
/// The most bytes of a link's URL.
const MAX_URL: usize = 2048;

/// The `[join]` table as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct JoinFile {
    /// The links of the pause menu, label to URL.
    pub server_links: BTreeMap<String, String>,
    /// Ask players to accept the code of conduct.
    pub enable_code_of_conduct: bool,
    /// The folder with the code of conduct.
    pub code_of_conduct_dir: String,
    /// Milliseconds a player has to accept it.
    pub code_of_conduct_timeout_ms: u64,
    /// The `[join.resource-pack]` table.
    pub resource_pack: PackFile,
}

impl Default for JoinFile {
    fn default() -> Self {
        Self {
            server_links: BTreeMap::new(),
            enable_code_of_conduct: false,
            code_of_conduct_dir: "codeofconduct".to_owned(),
            code_of_conduct_timeout_ms: 300_000,
            resource_pack: PackFile::default(),
        }
    }
}

/// What a player is shown while joining.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinSettings {
    /// The links of the pause menu, as label and URL, in the order of the labels.
    pub links: Vec<(String, String)>,
    /// The code of conduct, when it is on.
    pub code_of_conduct: Option<ConductSettings>,
    /// The resource pack offered to players, when a URL is set.
    pub resource_pack: Option<PackSettings>,
}

/// Where the code of conduct is and how long a player may read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConductSettings {
    /// The folder with one `<language>.txt` for each language.
    pub dir: PathBuf,
    /// How long a player has to accept.
    pub timeout: Duration,
}

pub(crate) fn settings(f: &JoinFile) -> Result<JoinSettings, ConfigError> {
    if f.code_of_conduct_timeout_ms == 0 {
        return Err(value(
            "join.code-of-conduct-timeout-ms",
            "must be at least 1",
        ));
    }
    Ok(JoinSettings {
        links: links(&f.server_links)?,
        resource_pack: pack::settings(&f.resource_pack)?,
        code_of_conduct: f.enable_code_of_conduct.then(|| ConductSettings {
            dir: PathBuf::from(&f.code_of_conduct_dir),
            timeout: Duration::from_millis(f.code_of_conduct_timeout_ms),
        }),
    })
}

fn links(links: &BTreeMap<String, String>) -> Result<Vec<(String, String)>, ConfigError> {
    let links: Vec<(String, String)> = links.clone().into_iter().collect();
    check_links(&links).map_err(|why| value("join.server-links", why))?;
    Ok(links)
}

/// Whether the client takes these links of the pause menu, as label and URL.
///
/// # Errors
///
/// Says which limit the links break.
pub fn check_links(links: &[(String, String)]) -> Result<(), String> {
    if links.len() > MAX_LINKS {
        return Err(format!("at most {MAX_LINKS} links"));
    }
    for (label, url) in links {
        if label.is_empty() || label.chars().count() > MAX_LABEL {
            return Err(format!(
                "a label has 1 to {MAX_LABEL} characters: {label:?}"
            ));
        }
        if !is_web_url(url) {
            return Err(format!(
                "{label:?} needs an http or https URL of at most {MAX_URL} bytes"
            ));
        }
    }
    Ok(())
}

/// Whether the client accepts `url`: a web address with a host, and none of
/// the characters that a Java URI refuses.
fn is_web_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    url.len() <= MAX_URL
        && !rest.is_empty()
        && !rest.starts_with(['/', '?', '#'])
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "\"<>\\^`{|}".contains(c))
}

/// The keys of the table, for [`crate::config::KEYS`].
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "join.server-links",
        doc: "Links in the pause menu, as `{ label = \"https://…\" }`. The labels `bug-report` (vanilla's `bug-report-link`), `community-guidelines`, `support`, `status`, `feedback`, `community`, `website`, `forums`, `news` and `announcements` are shown in the player's language; any other label is shown as written.",
    },
    Key {
        name: "join.enable-code-of-conduct",
        doc: "Ask every player to accept the code of conduct before they play.",
    },
    Key {
        name: "join.code-of-conduct-dir",
        doc: "Folder with the code of conduct, one `<language>.txt` for each language, such as `en_us.txt`. A player gets their language, else `en_us`, else the first file.",
    },
    Key {
        name: "join.code-of-conduct-timeout-ms",
        doc: "Milliseconds a player has to accept the code of conduct. This time does not count against `pre-play-timeout-ms`.",
    },
];

#[cfg(test)]
mod tests {
    use crate::config::Config;

    #[test]
    fn links_must_be_web_addresses() {
        let ok = |url: &str| {
            Config::from_toml(&format!("join.server-links = {{ website = {url:?} }}")).is_ok()
        };
        assert!(ok("https://example.com/a?b=c#d"));
        assert!(ok("http://example.com"));
        for bad in [
            "",
            "example.com",
            "https://",
            "https:///path",
            "ftp://example.com",
            "javascript:alert(1)",
            "https://exa mple.com",
            "https://example.com/{x}",
        ] {
            assert!(!ok(bad), "{bad}");
        }
    }

    #[test]
    fn links_are_bounded() {
        let many: Vec<String> = (0..33)
            .map(|i| format!("l{i} = \"https://x.test\""))
            .collect();
        let text = format!("join.server-links = {{ {} }}", many.join(", "));
        assert!(Config::from_toml(&text).is_err());
        assert!(Config::from_toml("join.code-of-conduct-timeout-ms = 0").is_err());
    }
}
