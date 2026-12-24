//! Who may connect, checked on the WebSocket handshake as vanilla 26.4.1
//! checks it: the secret in `Authorization: Bearer`, or in
//! `Sec-WebSocket-Protocol: minecraft-v1,<secret>` with an allowed `Origin`.

use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::header::{
    AUTHORIZATION, CONNECTION, CONTENT_LENGTH, CONTENT_TYPE, ORIGIN, SEC_WEBSOCKET_PROTOCOL,
};
use tokio_tungstenite::tungstenite::http::uri::PathAndQuery;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue, StatusCode};

const SUBPROTOCOL: &str = "minecraft-v1";

/// Why a client is refused, in vanilla's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Refusal {
    MissingKey,
    InvalidKey,
    Origin,
}

impl Refusal {
    const fn message(self) -> &'static str {
        match self {
            Self::MissingKey => "Missing API key",
            Self::InvalidKey => "Invalid API key",
            Self::Origin => "Origin Not Allowed",
        }
    }
}

/// What the handshake is checked against.
pub(super) struct Rules {
    pub(super) secret: String,
    pub(super) allowed_origins: Vec<String>,
}

fn header<'a>(request: &'a Request, name: &HeaderName) -> Option<&'a str> {
    request.headers().get(name)?.to_str().ok()
}

fn token<'a>(request: &'a Request, name: &HeaderName, prefix: &str) -> Option<&'a str> {
    let token = header(request, name)?.strip_prefix(prefix)?.trim();
    (!token.is_empty()).then_some(token)
}

impl Rules {
    fn key(&self, sent: &str) -> Result<(), Refusal> {
        if crate::instance::guard::same(sent.as_bytes(), self.secret.as_bytes()) {
            Ok(())
        } else {
            Err(Refusal::InvalidKey)
        }
    }

    /// `Ok(true)` when the secret came as a subprotocol.
    fn check(&self, request: &Request) -> Result<bool, Refusal> {
        // A client that can set this header is no browser, so no origin is asked.
        if let Some(sent) = token(request, &AUTHORIZATION, "Bearer ") {
            return self.key(sent).map(|()| false);
        }
        let sent =
            token(request, &SEC_WEBSOCKET_PROTOCOL, "minecraft-v1,").ok_or(Refusal::MissingKey)?;
        let origin = header(request, &ORIGIN).filter(|o| !o.is_empty());
        if !origin.is_some_and(|o| self.allowed_origins.iter().any(|a| a == o)) {
            return Err(Refusal::Origin);
        }
        self.key(sent).map(|()| true)
    }

    /// The answer to the handshake; `refused` gets why.
    pub(super) fn answer(
        &self,
        request: &Request,
        mut response: Response,
        locked: bool,
        refused: &mut Option<Refusal>,
    ) -> Result<Response, ErrorResponse> {
        if request.uri().path_and_query().map(PathAndQuery::as_str) != Some("/") {
            return Err(error(StatusCode::NOT_FOUND, "Not Found", None));
        }
        if locked {
            return Err(error(StatusCode::UNAUTHORIZED, "Unauthorized", None));
        }
        match self.check(request) {
            Ok(subprotocol) => {
                if subprotocol {
                    let value = HeaderValue::from_static(SUBPROTOCOL);
                    response.headers_mut().insert(SEC_WEBSOCKET_PROTOCOL, value);
                }
                Ok(response)
            }
            Err(why) => {
                *refused = Some(why);
                Err(error(
                    StatusCode::UNAUTHORIZED,
                    "Unauthorized",
                    Some(why.message()),
                ))
            }
        }
    }
}

fn error(status: StatusCode, name: &str, message: Option<&str>) -> ErrorResponse {
    let body = serde_json::json!({ "error": name, "message": message.unwrap_or(name) }).to_string();
    let length = HeaderValue::from(body.len());
    let mut response = ErrorResponse::new(Some(body));
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    headers.insert(CONTENT_LENGTH, length);
    headers.insert(CONNECTION, HeaderValue::from_static("close"));
    response
}
