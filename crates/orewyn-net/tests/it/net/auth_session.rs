//! The session check against a hostile service: answers have a size limit,
//! redirects are not followed and a bad discovery answer is not kept.

use orewyn_model::clock::SystemClock;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use orewyn_net::auth::session::{SessionError, SessionService};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use uuid::Uuid;

/// The address of the player who logs in.
const CLIENT: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// Answers every request with what `answer` makes of its bytes, and returns
/// the address it listens on.
async fn serve(answer: impl Fn(&str) -> String + Send + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = vec![0u8; 4096];
            let n = stream.read(&mut request).await.unwrap_or(0);
            let head = String::from_utf8_lossy(request.get(..n).unwrap_or_default());
            let _ = stream.write_all(answer(&head).as_bytes()).await;
        }
    });
    addr.to_string()
}

fn response(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// A discovery document with every endpoint at `uri`.
fn discovery(uri: &str) -> String {
    let at = format!(r#"{{"uri":"{uri}"}}"#);
    response(
        "200 OK",
        &format!(
            r#"{{"discovery":{{"session":{{"endpoints":{{"verify":{at},"getProfileById":{at}}}}},"profiles":{{"endpoints":{{"getByName":{at}}}}}}}}}"#
        ),
    )
}

/// Serves the discovery document, and `body_len` bytes for every other request.
async fn stub(body_len: usize) -> String {
    let listener = serve(move |head| {
        if head.starts_with("GET /discovery") {
            let host = head
                .split("host: ")
                .nth(1)
                .and_then(|h| h.split('\r').next());
            discovery(&format!("http://{}/verify", host.unwrap_or_default()))
        } else {
            let id = "0".repeat(body_len);
            response("200 OK", &format!(r#"{{"id":"{id}"}}"#))
        }
    });
    format!("http://{}/discovery", listener.await)
}

fn service(url: &str) -> SessionService {
    SessionService::new(url, Duration::from_secs(5), Arc::new(SystemClock)).unwrap()
}

#[tokio::test]
async fn an_answer_over_the_size_limit_is_refused() {
    let url = stub(1024 * 1024).await;
    let service = service(&url);
    let Err(SessionError::Unavailable(reason)) = service.has_joined("Steve", "id", CLIENT).await
    else {
        panic!("a 1 MiB profile was read");
    };
    assert!(reason.contains("over the limit"), "{reason}");
}

#[tokio::test]
async fn a_short_answer_is_read() {
    // 32 zeros are a valid UUID.
    let url = stub(32).await;
    let service = service(&url);
    let profile = service
        .has_joined("Steve", "id", CLIENT)
        .await
        .unwrap()
        .unwrap();
    assert!(profile.id.is_nil());
}

/// The error text is what the log line of a failed login or lookup holds.
#[tokio::test]
async fn a_failed_request_keeps_its_url_out_of_the_error() {
    // Endpoints on a port that nothing listens on.
    let stub = serve(|_| discovery("http://127.0.0.1:1/planted-path/{name}{profileId}"));
    let dead = service(&format!("http://{}/discovery", stub.await));
    let no_discovery = service("http://127.0.0.1:1/planted-path?key=planted");
    let errors = [
        dead.has_joined("Steve", "planted-id", CLIENT)
            .await
            .map(drop),
        dead.by_name("Steve").await.map(drop),
        dead.by_id(Uuid::nil()).await.map(drop),
        no_discovery
            .has_joined("Steve", "planted-id", CLIENT)
            .await
            .map(drop),
    ];
    for error in errors {
        let text = error.unwrap_err().to_string();
        for part in ["http:", "127.0.0.1", "planted", "Steve", "00000000"] {
            assert!(!text.contains(part), "{text}");
        }
    }
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let elsewhere = serve(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        response("204 No Content", "")
    })
    .await;
    let moved = format!("302 Found\r\nlocation: http://{elsewhere}/");
    let to = moved.clone();
    let endpoint = serve(move |_| response(&to, "")).await;
    let front = serve(move |_| discovery(&format!("http://{endpoint}/"))).await;
    let redirected = service(&format!("http://{front}/discovery"));
    let discovery_moved = serve(move |_| response(&moved, "")).await;
    let discovery_moved = service(&format!("http://{discovery_moved}/discovery"));
    let answers = [
        redirected.has_joined("Steve", "id", CLIENT).await.map(drop),
        redirected.by_name("Steve").await.map(drop),
        redirected.by_id(Uuid::nil()).await.map(drop),
        discovery_moved
            .has_joined("Steve", "id", CLIENT)
            .await
            .map(drop),
    ];
    assert_eq!(asked.load(Ordering::SeqCst), 0);
    for answer in answers {
        assert!(matches!(answer, Err(SessionError::Unavailable(_))));
    }
}

#[tokio::test]
async fn a_bad_discovery_answer_is_not_kept() {
    let players = serve(|_| response("204 No Content", "")).await;
    let asked = AtomicUsize::new(0);
    let front = serve(move |_| {
        if asked.fetch_add(1, Ordering::SeqCst) == 0 {
            response("200 OK", "{}")
        } else {
            discovery(&format!("http://{players}/"))
        }
    })
    .await;
    let service = service(&format!("http://{front}/discovery"));
    assert!(service.has_joined("Steve", "id", CLIENT).await.is_err());
    assert!(
        service
            .has_joined("Steve", "id", CLIENT)
            .await
            .unwrap()
            .is_none()
    );
}

/// The query of the session check for a player at `address`.
async fn asked(check: bool, address: &str) -> String {
    let (sent, query) = std::sync::mpsc::channel();
    let players = serve(move |head| {
        sent.send(head.lines().next().unwrap_or_default().to_owned())
            .unwrap();
        response("204 No Content", "")
    })
    .await;
    let front = serve(move |_| discovery(&format!("http://{players}/verify"))).await;
    let service = service(&format!("http://{front}/discovery")).checking_addresses(check);
    let answer = service.has_joined("Steve", "id", address.parse().unwrap());
    assert!(answer.await.unwrap().is_none());
    query.recv().unwrap()
}

#[tokio::test]
async fn the_address_is_sent_as_vanilla_writes_it_and_only_when_checked() {
    let plain = "GET /verify?username=Steve&serverId=id";
    assert_eq!(asked(false, "192.0.2.7").await, format!("{plain} HTTP/1.1"));
    for (address, ip) in [
        ("192.0.2.7", "192.0.2.7"),
        ("::ffff:192.0.2.7", "192.0.2.7"),
        ("2001:db8::1", "2001%3Adb8%3A0%3A0%3A0%3A0%3A0%3A1"),
    ] {
        assert_eq!(
            asked(true, address).await,
            format!("{plain}&ip={ip} HTTP/1.1")
        );
    }
}
