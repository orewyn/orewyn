//! A small management client: the WebSocket handshake and JSON over it.

use std::net::SocketAddr;

use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest as _;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{WebSocketStream, client_async};

pub const SECRET: &str = "abcdefghijABCDEFGHIJ01234567890123456789";

pub struct Client<S = TcpStream>(pub WebSocketStream<S>);

/// Opens the WebSocket over `stream`; `Err` holds the HTTP status and body.
pub async fn open<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    headers: &[(&'static str, &str)],
) -> Result<(Client<S>, Option<String>), (u16, String)> {
    let mut request = "ws://localhost/".into_client_request().expect("a URL");
    for (name, value) in headers {
        let value = value.parse().expect("a header value");
        request.headers_mut().insert(*name, value);
    }
    match client_async(request, stream).await {
        Ok((socket, response)) => {
            let protocol = response.headers().get("sec-websocket-protocol");
            let protocol = protocol.map(|p| p.to_str().expect("text").to_owned());
            Ok((Client(socket), protocol))
        }
        Err(Error::Http(response)) => {
            let status = response.status().as_u16();
            let body = response.into_body().unwrap_or_default();
            Err((status, String::from_utf8(body).expect("utf-8")))
        }
        Err(e) => panic!("handshake: {e}"),
    }
}

/// Connects with the secret as a bearer token.
pub async fn connect(addr: SocketAddr) -> Client {
    let stream = TcpStream::connect(addr).await.expect("listening");
    let bearer = format!("Bearer {SECRET}");
    open(stream, &[("authorization", &bearer)])
        .await
        .unwrap_or_else(|e| panic!("refused: {e:?}"))
        .0
}

impl<S: AsyncRead + AsyncWrite + Unpin> Client<S> {
    pub async fn send(&mut self, text: &str) {
        self.0.send(Message::text(text)).await.expect("sent");
    }

    /// The next message, or `None` when the connection ended.
    pub async fn next(&mut self) -> Option<Message> {
        let next = tokio::time::timeout(std::time::Duration::from_secs(20), self.0.next());
        next.await.expect("an answer in time")?.ok()
    }

    pub async fn recv(&mut self) -> Value {
        match self.next().await {
            Some(Message::Text(text)) => serde_json::from_str(&text).expect("JSON"),
            other => panic!("not a text message: {other:?}"),
        }
    }

    /// Calls `method` and returns the whole response. Notifications that
    /// come first are passed over.
    pub async fn call(&mut self, method: &str) -> Value {
        self.request(json!({ "jsonrpc": "2.0", "method": method, "id": 1 }))
            .await
    }

    /// Calls `method` with its one parameter.
    pub async fn call_with(&mut self, method: &str, param: Value) -> Value {
        let request = json!({ "jsonrpc": "2.0", "method": method, "params": [param], "id": 1 });
        self.request(request).await
    }

    async fn request(&mut self, request: Value) -> Value {
        self.send(&request.to_string()).await;
        loop {
            let answer = self.recv().await;
            if !answer["id"].is_null() {
                return answer;
            }
        }
    }

    /// The next notification: its name after `notification/`, and its value.
    /// `server/activity`, which each login may send, is passed over.
    pub async fn notification(&mut self) -> (String, Value) {
        loop {
            let got = self.recv().await;
            let method = got["method"].as_str().expect("a notification");
            let kind = method.strip_prefix("minecraft:notification/");
            let kind = kind.expect("a notification");
            if kind != "server/activity" {
                return (kind.to_owned(), got["params"][0].clone());
            }
        }
    }
}
