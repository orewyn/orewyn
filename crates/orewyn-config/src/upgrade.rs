//! The version of the config schema
//! ([ADR-3561](../../../docs/adr/ADR-3561-the-config-version-stays-0-before-release.md)),
//! and how the files of earlier builds are read.

use toml::{Table, Value};

use crate::config::settings::value;
use crate::config::{ConfigError, ConfigFile};

/// The schema that this build reads. It stays 0 until Orewyn 1.0. After that,
/// raise it when a key is renamed, removed or changes its meaning or default,
/// and upgrade the older file.
pub const CONFIG_VERSION: u32 = 0;

/// The newest version that a build counted to before the count went back to 0.
/// Such a file is read as one of version 0.
const NEWEST_BEFORE_RESET: u32 = 3;

const KEY: &str = "config-version";

/// `worlds.job-share` was the share of a tick that made chunks. No tick makes them now
/// ([ADR-0550](../../../docs/adr/ADR-0550-chunks-are-made-beside-the-ticks.md)).
fn chunks_left_the_tick(file: &mut Table) {
    if let Some(Value::Table(worlds)) = file.get_mut("worlds") {
        worlds.remove("job-share");
    }
}

/// `enforce-secure-chat` became `chat-signing`
/// ([ADR-2622](../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)). A value
/// that is no flag stays, so that it is refused.
fn chat_signing_replaced_a_flag(file: &mut Table) {
    const OLD: &str = "enforce-secure-chat";
    let Some(required) = file.get(OLD).and_then(Value::as_bool) else {
        return;
    };
    file.remove(OLD);
    let signing = if required { "require" } else { "relay" };
    file.entry("chat-signing").or_insert(signing.into());
}

/// The keys of a config file, with the keys of earlier builds replaced, and as
/// written.
pub(super) fn upgraded(text: &str) -> Result<(Table, Table), ConfigError> {
    let parse = |e: toml::de::Error| ConfigError::parse(&e, text);
    let mut table: Table = toml::from_str(text).map_err(parse)?;
    check_version(table.get(KEY))?;
    let written = table.clone();
    chunks_left_the_tick(&mut table);
    chat_signing_replaced_a_flag(&mut table);
    Ok((table, written))
}

/// Parses the text of a config file of this or an earlier build.
pub(super) fn read(text: &str) -> Result<ConfigFile, ConfigError> {
    let parse = |e: toml::de::Error| ConfigError::parse(&e, text);
    let (table, written) = upgraded(text)?;
    // The text, when nothing was replaced, so that errors name their line.
    if table == written {
        toml::from_str(text).map_err(parse)
    } else {
        table.try_into().map_err(parse)
    }
}

/// Checked before the keys, so that a newer file is named as such and not by
/// the first key that this build does not know.
fn check_version(written: Option<&Value>) -> Result<(), ConfigError> {
    let Some(written) = written else {
        return Ok(());
    };
    written
        .as_integer()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v <= NEWEST_BEFORE_RESET)
        .map(drop)
        .ok_or_else(|| {
            value(
                KEY,
                format!(
                    "{written} is not a version that this Orewyn reads; \
                     set it to {CONFIG_VERSION}"
                ),
            )
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::*;
    use crate::config::{ChatSigning, Config, default_file_text};

    #[test]
    fn a_fresh_file_is_of_version_0() {
        let text = default_file_text();
        assert!(text.contains("\nconfig-version = 0\n"), "{text}");
    }

    #[test]
    fn a_file_of_an_earlier_count_is_read() {
        for version in 0..=NEWEST_BEFORE_RESET {
            assert!(read(&format!("config-version = {version}")).is_ok());
        }
    }

    #[test]
    fn a_newer_file_is_refused_by_its_version_before_its_keys() {
        let text = "config-version = 1000\nkey-of-the-future = true";
        let error = Config::from_toml(text).unwrap_err().to_string();
        assert!(error.contains("`config-version`"), "{error}");
    }

    #[test]
    fn a_key_that_is_gone_is_left_out() {
        let text = "[worlds]\njob-share = 50\nunload-delay = 7";
        assert_eq!(read(text).unwrap().worlds.unload_delay, 7);
    }

    #[test]
    fn the_old_secure_chat_flag_becomes_chat_signing() {
        for (old, signing) in [
            ("true", ChatSigning::Require),
            ("false", ChatSigning::Relay),
        ] {
            let text = format!("enforce-secure-chat = {old}");
            assert_eq!(read(&text).unwrap().chat_signing, signing);
        }
        let both = "enforce-secure-chat = false\nchat-signing = \"off\"";
        assert_eq!(read(both).unwrap().chat_signing, ChatSigning::Off);
        assert!(read("enforce-secure-chat = 1").is_err());
    }

    #[test]
    fn a_version_that_is_no_count_is_refused() {
        for text in ["config-version = -1", "config-version = \"1\""] {
            let error = Config::from_toml(text).unwrap_err().to_string();
            assert!(error.contains("`config-version`"), "{text}: {error}");
        }
    }
}
