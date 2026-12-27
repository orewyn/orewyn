//! The bytes of `host:http`: the request that the instance hands a plugin and
//! the response that the plugin gives back
//! ([ADR-0232](../../../docs/adr/ADR-0232-plugins-serve-http-through-the-instance.md)).

use alloc::string::String;
use alloc::vec::Vec;

use crate::world::db::Wire;

/// The largest body of a request, in bytes.
pub const MAX_REQUEST_BODY: usize = 1024 * 1024;
/// The largest body of a response, in bytes.
pub const MAX_RESPONSE_BODY: usize = 8 * 1024 * 1024;
/// The most headers of a response.
pub const MAX_HEADERS: usize = 64;

/// A request, as the plugin gets it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "report", derive(serde::Serialize, serde::Deserialize))]
pub struct Request {
    /// The method, such as `GET`.
    pub method: String,
    /// The path below the plugin's own prefix. It starts with `/`.
    pub path: String,
    /// The text after `?`, not decoded. It is empty without a `?`.
    pub query: String,
    /// The headers, with names in lower case.
    pub headers: Vec<(String, String)>,
    /// The body, at most [`MAX_REQUEST_BODY`] bytes.
    pub body: Vec<u8>,
}

/// A response of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Response {
    /// The status code, 200 to 599.
    pub status: u16,
    /// Headers. The instance sets `content-length` and the connection headers itself.
    pub headers: Vec<(String, String)>,
    /// The body, at most [`MAX_RESPONSE_BODY`] bytes.
    pub body: Vec<u8>,
}

impl Request {
    /// The value of the first header with this name, in any case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

impl Response {
    /// An empty response with this status.
    #[must_use]
    pub const fn new(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    /// Adds a header.
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Sets the body and its `content-type`.
    #[must_use]
    pub fn body(mut self, content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self.header("content-type", content_type)
    }

    /// Why the instance would not send this response, if it would not.
    #[must_use]
    pub fn refusal(&self) -> Option<&'static str> {
        const OWN: [&str; 4] = [
            "content-length",
            "transfer-encoding",
            "connection",
            "upgrade",
        ];
        let token = |c: u8| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c);
        if !(200..=599).contains(&self.status) {
            return Some("the status is not 200 to 599");
        }
        if self.body.len() > MAX_RESPONSE_BODY {
            return Some("the body is over 8 MiB");
        }
        if self.headers.len() > MAX_HEADERS {
            return Some("more than 64 headers");
        }
        for (name, value) in &self.headers {
            if name.is_empty() || !name.bytes().all(token) {
                return Some("a header name is not a token");
            }
            if OWN.iter().any(|o| name.eq_ignore_ascii_case(o)) {
                return Some("the instance sets that header itself");
            }
            if value.len() > 8192 || value.bytes().any(|c| c < b' ' && c != b'\t' || c == 127) {
                return Some("a header value is too long or has a control character");
            }
        }
        None
    }
}

pub(super) fn put_bytes(b: &[u8], out: &mut Vec<u8>) {
    u32::try_from(b.len()).unwrap_or(u32::MAX).put(out);
    out.extend_from_slice(b);
}

pub(super) fn take_bytes(input: &mut &[u8]) -> Option<Vec<u8>> {
    let n = usize::try_from(u32::take(input)?).ok()?;
    let (head, rest) = input.split_at_checked(n)?;
    *input = rest;
    Some(head.to_vec())
}

pub(super) fn put_headers(headers: &[(String, String)], out: &mut Vec<u8>) {
    u32::try_from(headers.len()).unwrap_or(u32::MAX).put(out);
    for (name, value) in headers {
        name.put(out);
        value.put(out);
    }
}

pub(super) fn take_headers(input: &mut &[u8]) -> Option<Vec<(String, String)>> {
    // No capacity from the count: it is not yet backed by bytes.
    (0..u32::take(input)?)
        .map(|_| Some((String::take(input)?, String::take(input)?)))
        .collect()
}

impl Wire for Request {
    fn put(&self, out: &mut Vec<u8>) {
        self.method.put(out);
        self.path.put(out);
        self.query.put(out);
        put_headers(&self.headers, out);
        put_bytes(&self.body, out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            method: String::take(input)?,
            path: String::take(input)?,
            query: String::take(input)?,
            headers: take_headers(input)?,
            body: take_bytes(input)?,
        })
    }
}

impl Wire for Response {
    fn put(&self, out: &mut Vec<u8>) {
        u32::from(self.status).put(out);
        put_headers(&self.headers, out);
        put_bytes(&self.body, out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            status: u16::try_from(u32::take(input)?).ok()?,
            headers: take_headers(input)?,
            body: take_bytes(input)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::world::db::{decode, encode};

    proptest! {
        #[test]
        fn any_bytes_decode_without_a_panic(bytes in proptest::collection::vec(any::<u8>(), 0..256)) {
            let _ = decode::<Request>(&bytes);
            let _ = decode::<Response>(&bytes);
        }
    }

    #[test]
    fn a_response_round_trips_and_refuses_its_own_headers() {
        let response = Response::new(200).body("text/plain", *b"hi");
        assert_eq!(decode(&encode(&response)), Some(response.clone()));
        assert_eq!(response.refusal(), None);
        assert!(response.header("Content-Length", "2").refusal().is_some());
        assert!(Response::new(200).header("x", "a\r\nb").refusal().is_some());
        assert!(Response::new(101).refusal().is_some());
    }
}
