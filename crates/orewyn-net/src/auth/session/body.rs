//! Reading an answer of the services with a size limit, and the rule that
//! the session check stays on TLS
//! ([ADR-0116](../../../../docs/adr/ADR-0116-security-standards-and-their-guard-rails.md)).

use super::{SessionError, failed, unavailable};

/// The longest answer orewyn reads. A profile with its signed textures is a
/// few KiB, and the discovery document is smaller.
pub(super) const MAX_BODY: usize = 256 * 1024;

/// Reads the body as text, and stops at [`MAX_BODY`]: an answer without an
/// end must not fill the memory.
pub(super) async fn text(mut response: reqwest::Response) -> Result<String, SessionError> {
    let mut out = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(failed)? {
        if out.len().saturating_add(chunk.len()) > MAX_BODY {
            return Err(unavailable(format!(
                "the answer is over the limit of {MAX_BODY} bytes"
            )));
        }
        out.extend_from_slice(&chunk);
    }
    String::from_utf8(out).map_err(unavailable)
}

/// The discovery document that `text` holds.
pub(super) fn document(text: &str) -> Result<serde_json::Value, SessionError> {
    serde_json::from_str(text).map_err(unavailable)
}

/// The address at `pointer` in the discovery document read from `discovery_url`.
pub(super) fn endpoint_in(
    discovery_url: &str,
    doc: &serde_json::Value,
    pointer: &str,
) -> Result<String, SessionError> {
    let url = doc
        .pointer(pointer)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| unavailable(format!("the discovery document has no {pointer}")))?;
    if !keeps_tls(discovery_url, url) {
        return Err(unavailable(
            "the discovery document names an endpoint that is not https",
        ));
    }
    Ok(url.to_owned())
}

/// Whether the verify endpoint is as safe as the discovery document that
/// names it: a document read over `https` cannot send the check to `http`.
pub(super) fn keeps_tls(discovery_url: &str, verify_url: &str) -> bool {
    verify_url.starts_with("https://")
        || (verify_url.starts_with("http://") && discovery_url.starts_with("http://"))
}

#[cfg(test)]
mod tests {
    use super::keeps_tls;

    #[test]
    fn an_https_document_cannot_name_an_http_endpoint() {
        let https = "https://discovery.example/doc";
        let http = "http://127.0.0.1:1/doc";
        assert!(keeps_tls(https, "https://session.example/verify"));
        assert!(!keeps_tls(https, "http://session.example/verify"));
        assert!(!keeps_tls(https, "ftp://session.example/verify"));
        // A local stub is plain http on both sides.
        assert!(keeps_tls(http, "http://127.0.0.1:1/verify"));
        assert!(keeps_tls(http, "https://session.example/verify"));
    }
}
