//! The session check against a hostile service: answers have a size limit.
#![allow(clippy::unwrap_used, reason = "tests fail loudly on a broken stub")]

use std::time::Duration;

use orewyn::net::auth::session::{SessionError, SessionService};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Serves the discovery document, and `body_len` bytes for every other request.
async fn stub(body_len: usize) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut request = vec![0u8; 4096];
                let n = stream.read(&mut request).await.unwrap_or(0);
                let head = String::from_utf8_lossy(request.get(..n).unwrap_or_default());
                let body = if head.starts_with("GET /discovery") {
                    format!(
                        r#"{{"discovery":{{"session":{{"endpoints":{{"verify":{{"uri":"http://{addr}/verify"}}}}}}}}}}"#
                    )
                } else {
                    format!(r#"{{"id":"{}"}}"#, "0".repeat(body_len))
                };
                let answer = format!(
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(answer.as_bytes()).await;
            });
        }
    });
    format!("http://{addr}/discovery")
}

#[tokio::test]
async fn an_answer_over_the_size_limit_is_refused() {
    let url = stub(1024 * 1024).await;
    let service = SessionService::new(&url, Duration::from_secs(5)).unwrap();
    let Err(SessionError::Unavailable(reason)) = service.has_joined("Steve", "id").await else {
        panic!("a 1 MiB profile was read");
    };
    assert!(reason.contains("over the limit"), "{reason}");
}

#[tokio::test]
async fn a_short_answer_is_read() {
    // 32 zeros are a valid UUID.
    let url = stub(32).await;
    let service = SessionService::new(&url, Duration::from_secs(5)).unwrap();
    let profile = service.has_joined("Steve", "id").await.unwrap().unwrap();
    assert!(profile.id.is_nil());
}

/// A discovery document whose endpoints are on a port that nothing listens on.
async fn dead_endpoints() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let dead = "http://127.0.0.1:1/planted-path/{name}";
        let body = format!(
            r#"{{"discovery":{{"session":{{"endpoints":{{"verify":{{"uri":"{dead}"}}}}}},"profiles":{{"endpoints":{{"getByName":{{"uri":"{dead}"}}}}}}}}}}"#
        );
        let answer = format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        while let Ok((mut stream, _)) = listener.accept().await {
            let _ = stream.read(&mut [0u8; 4096]).await;
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    format!("http://{addr}/discovery")
}

/// The error text is what the log line of a failed login or lookup holds.
#[tokio::test]
async fn a_failed_request_keeps_its_url_out_of_the_error() {
    let service = |url: &str| SessionService::new(url, Duration::from_secs(5)).unwrap();
    let dead = service(&dead_endpoints().await);
    let no_discovery = service("http://127.0.0.1:1/planted-path?key=planted");
    let errors = [
        dead.has_joined("Steve", "planted-id").await.map(drop),
        dead.by_name("Steve").await.map(drop),
        no_discovery
            .has_joined("Steve", "planted-id")
            .await
            .map(drop),
    ];
    for error in errors {
        let text = error.unwrap_err().to_string();
        for part in ["http:", "127.0.0.1", "planted", "Steve"] {
            assert!(!text.contains(part), "{text}");
        }
    }
}
