//! The bytes of `host:http/send`: the request that a plugin sends and what the instance
//! answers ([ADR-0374](../../../docs/adr/ADR-0374-plugins-send-http-requests.md)).

use alloc::string::String;
use alloc::vec::Vec;

use crate::world::db::Wire;
use crate::world::http::{Response, put_bytes, put_headers, take_bytes, take_headers};

/// The largest body of a request that a plugin sends, in bytes.
pub const MAX_SENT_BODY: usize = 1024 * 1024;
/// The largest body of an answer, in bytes.
pub const MAX_ANSWER_BODY: usize = 1024 * 1024;

/// A request that a plugin sends.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outgoing {
    /// The method, such as `GET`.
    pub method: String,
    /// The whole URL, `http://` or `https://`.
    pub url: String,
    /// The headers. The instance sets `host`, `content-length` and the connection
    /// headers itself.
    pub headers: Vec<(String, String)>,
    /// The body, at most [`MAX_SENT_BODY`] bytes.
    pub body: Vec<u8>,
}

/// What came of a request: the response of the server, or why there is none. A reason
/// never holds the URL, which can carry a secret.
pub type Outcome = Result<Response, String>;

impl Outgoing {
    /// A `GET` of `url`.
    #[must_use]
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: "GET".into(),
            url: url.into(),
            ..Self::default()
        }
    }

    /// A `POST` of `body` to `url`.
    #[must_use]
    pub fn post(url: impl Into<String>, content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            method: "POST".into(),
            url: url.into(),
            headers: Vec::new(),
            body: body.into(),
        }
        .header("content-type", content_type)
    }

    /// Adds a header.
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

impl Wire for Outgoing {
    fn put(&self, out: &mut Vec<u8>) {
        self.method.put(out);
        self.url.put(out);
        put_headers(&self.headers, out);
        put_bytes(&self.body, out);
    }
    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            method: String::take(input)?,
            url: String::take(input)?,
            headers: take_headers(input)?,
            body: take_bytes(input)?,
        })
    }
}

/// The bytes of an outcome: a tag (0 a response, 1 a reason), then it.
#[must_use]
pub fn encode(outcome: &Outcome) -> Vec<u8> {
    let mut out = Vec::new();
    match outcome {
        Ok(response) => {
            0u32.put(&mut out);
            response.put(&mut out);
        }
        Err(why) => {
            1u32.put(&mut out);
            why.put(&mut out);
        }
    }
    out
}

/// The outcome that `bytes` hold. `None` is when they are not one.
#[must_use]
pub fn decode(mut bytes: &[u8]) -> Option<Outcome> {
    let outcome = match u32::take(&mut bytes)? {
        0 => Ok(Response::take(&mut bytes)?),
        1 => Err(String::take(&mut bytes)?),
        _ => return None,
    };
    bytes.is_empty().then_some(outcome)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    proptest! {
        #[test]
        fn any_bytes_decode_without_a_panic(bytes in proptest::collection::vec(any::<u8>(), 0..256)) {
            let _ = decode(&bytes);
            let _ = crate::world::db::decode::<Outgoing>(&bytes);
        }
    }

    #[test]
    fn a_request_and_an_outcome_read_back() {
        let request = Outgoing::post("https://example.com/a", "text/plain", *b"hi");
        let bytes = crate::world::db::encode(&request);
        assert_eq!(crate::world::db::decode(&bytes), Some(request));
        for outcome in [Ok(Response::new(204)), Err(String::from("no"))] {
            assert_eq!(decode(&encode(&outcome)), Some(outcome));
        }
        assert_eq!(decode(b""), None);
    }
}
