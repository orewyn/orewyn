//! The host contract `host:resource-packs`
//! ([ADR i0442](../../../docs/adr/i0442-plugin-resource-packs.md)).

use crate::config::{check_pack_sha1, check_pack_url};
use crate::kernel::{PackChange, Sender, Worlds};
use crate::model::{PACKS_PER_PLUGIN, PackOffer, Text};
use crate::plugin::contracts::{ContractError, Handle, Value};

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

/// The most bytes of a prompt.
const MAX_PROMPT: usize = 32_767;

fn number(n: u8) -> Result<u8, ContractError> {
    if n < PACKS_PER_PLUGIN {
        return Ok(n);
    }
    Err(failed(format!(
        "a plugin numbers its packs from 0 to {}, not {n}",
        PACKS_PER_PLUGIN - 1
    )))
}

fn offer(
    n: u8,
    url: &str,
    sha1: &str,
    required: bool,
    prompt: &[u8],
) -> Result<PackOffer, ContractError> {
    check_pack_url(url).map_err(|why| failed(format!("the url {why}")))?;
    check_pack_sha1(sha1).map_err(|why| failed(format!("the hash {why}")))?;
    if prompt.len() > MAX_PROMPT {
        return Err(failed(format!("a prompt is at most {MAX_PROMPT} bytes")));
    }
    Ok(PackOffer {
        number: number(n)?,
        url: url.to_owned(),
        sha1: sha1.to_ascii_lowercase(),
        required,
        prompt: (!prompt.is_empty())
            .then(|| Text::from_wire(prompt, &|_| true).map_err(failed))
            .transpose()?,
    })
}

/// Answers one call; the player handle is the first argument.
pub(crate) fn call(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    player: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let change = match (function, rest) {
        (
            "offer",
            [
                Value::U8(n),
                Value::Str(url),
                Value::Str(sha1),
                Value::Bool(required),
                Value::Bytes(prompt),
            ],
        ) => PackChange::Push(Box::new(offer(*n, url, sha1, *required, prompt)?)),
        ("remove", [Value::U8(n)]) => PackChange::Pop(number(*n)?),
        (f, _) => {
            return Err(ContractError::BadCall(format!(
                "{f}: the arguments do not match the contract"
            )));
        }
    };
    worlds
        .resource_pack(by, player, change)
        .map(|()| Value::Unit)
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use super::offer;

    const SHA1: &str = "DA39A3EE5E6B4B0D3255BFEF95601890AFD80709";

    #[test]
    fn a_pack_needs_https_its_hash_and_a_number_below_the_limit() {
        let url = "https://example.com/p.zip";
        let ok = offer(15, url, SHA1, true, b"").unwrap();
        assert_eq!(ok.sha1, SHA1.to_ascii_lowercase());
        assert_eq!(ok.prompt, None);
        assert!(offer(16, url, SHA1, false, b"").is_err());
        assert!(offer(0, "http://example.com/p.zip", SHA1, false, b"").is_err());
        assert!(offer(0, url, "abc", false, b"").is_err());
    }
}
