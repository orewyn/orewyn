//! The characters of the permission names that a manifest asks for or declares
//! ([ADR-0641](../../../../../../docs/adr/ADR-0641-permission-names-are-visible-ascii.md)).

use std::collections::BTreeMap;

use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;
use crate::plugin::manifest::Permissions;

/// Refuses a permission or cluster service name with a character that an admin cannot see.
/// Such a name reaches the reason that a plugin stays off, where it could add a false line
/// or send an escape sequence to a terminal.
pub(in crate::plugin::manifest) fn visible(
    id: &PluginId,
    asked: &Permissions,
    named: &BTreeMap<String, u8>,
) -> Result<(), ManifestError> {
    let bad = asked
        .request
        .iter()
        .chain(&asked.cluster_services)
        .chain(named.keys())
        .find(|name| !name.chars().all(|c| c.is_ascii_graphic()));
    match bad {
        None => Ok(()),
        Some(name) => Err(ManifestError::Invalid {
            plugin: id.to_string(),
            reason: format!(
                "the permission name `{}` has a character that is not visible ASCII",
                name.escape_default()
            ),
        }),
    }
}

#[cfg(test)]
mod tests {
    use crate::plugin::manifest::{CodeCommand, Manifest, declare};

    fn refusal(tables: &str) -> String {
        let text = format!("id = \"test:a\"\nversion = \"1\"\n{tables}");
        Manifest::parse(&text).expect_err(tables).to_string()
    }

    #[test]
    fn a_name_with_an_invisible_character_is_refused_and_escaped() {
        let cases = [
            "[permissions]\nrequest = [\"host:log/write\\nfake line\"]",
            "[permissions]\nrequest = [\"host:log/\\u001b[2Jwrite\"]",
            "[permissions]\ncluster-services = [\"acme:bank\\u200b/api\"]",
            "[named-permissions]\n\"test:warp\\u202e\" = 0",
            "[named-permissions]\n\"other:\\rwarp\" = 0",
        ];
        for tables in cases {
            let reason = refusal(tables);
            assert!(reason.contains("not visible ASCII"), "{reason}");
            assert!(
                reason.chars().all(|c| c.is_ascii_graphic() || c == ' '),
                "{reason:?}"
            );
        }
    }

    #[test]
    fn an_unlisted_permission_of_a_command_is_escaped() {
        let mut manifest = Manifest::parse("id = \"test:a\"\nversion = \"1\"").expect("parses");
        let line = r#"{"plugin":"test:a","syntax":"warp","permission":"test:warp\nfake line"}"#;
        let command: CodeCommand = serde_json::from_str(line).expect("a command");
        let reason = declare(&mut manifest, &command)
            .expect_err("unlisted")
            .to_string();
        assert!(reason.contains("test:warp\\nfake line"), "{reason:?}");
        assert!(!reason.contains('\n'), "{reason:?}");
    }
}
