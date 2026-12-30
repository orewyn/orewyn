//! The links of the pause menu in `host:display`
//! ([ADR-0381](../../../docs/adr/ADR-0381-plugins-set-server-links.md)).

use crate::config::check_links;
use crate::kernel::{Sender, Worlds};
use crate::plugin::contracts::{ContractError, Value};

/// Reads the links: one a line, the URL, a space, the label. A URL that the
/// client takes has no space.
fn parse(text: &str) -> Result<Vec<(String, String)>, String> {
    let links = text
        .lines()
        .map(|line| {
            let (url, label) = line
                .split_once(' ')
                .ok_or_else(|| format!("a link is a URL and a label: {line:?}"))?;
            Ok((label.to_owned(), url.to_owned()))
        })
        .collect::<Result<Vec<_>, String>>()?;
    check_links(&links)?;
    Ok(links)
}

/// Answers the calls about server links.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    args: &[Value],
) -> Result<Value, ContractError> {
    let (player, links) = match (function, args) {
        ("server-links", [Value::Handle(p), Value::Str(l)]) => (Some(*p), Some(l)),
        ("clear-server-links", [Value::Handle(p)]) => (Some(*p), None),
        ("server-links-for-everyone", [Value::Str(l)]) => (None, Some(l)),
        ("clear-server-links-for-everyone", []) => (None, None),
        _ => return Err(ContractError::Failed(format!("unknown call {function}"))),
    };
    let asked = links
        .map(|l| parse(l))
        .transpose()
        .and_then(|links| worlds.server_links(by, player, links));
    asked.map(|()| Value::Unit).map_err(ContractError::Failed)
}

#[cfg(test)]
#[expect(clippy::indexing_slicing, reason = "a test")]
mod tests {
    use super::parse;

    #[test]
    fn a_line_is_a_url_and_a_label() {
        let links = parse("https://a.test/x Our Discord\nhttp://b.test website").unwrap();
        assert_eq!(
            links[0],
            ("Our Discord".to_owned(), "https://a.test/x".to_owned())
        );
        assert_eq!(links.len(), 2);
        assert_eq!(parse("").unwrap(), []);
        assert!(parse("https://a.test").is_err());
        assert!(parse("ftp://a.test files").is_err());
    }
}
