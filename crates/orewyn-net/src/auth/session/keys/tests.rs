use std::sync::Arc;
use std::time::Duration;

use orewyn_model::clock::{SystemClock, sleep};

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use super::{DAY, Schedule, ServiceKeys, SessionService, certificate_keys};

#[test]
fn the_answer_gives_its_keys_in_der() {
    let text = r#"{"playerCertificateKeys":[{"publicKey":"AQID"},{"publicKey":"BAU="}],"x":1}"#;
    assert_eq!(certificate_keys(text).unwrap(), [vec![1, 2, 3], vec![4, 5]]);
}

#[test]
fn an_answer_with_no_usable_keys_is_refused() {
    let many = vec![r#"{"publicKey":"AQID"}"#; 17].join(",");
    for text in [
        "{}".to_owned(),
        r#"{"playerCertificateKeys":[]}"#.to_owned(),
        r#"{"playerCertificateKeys":[{"publicKey":"*"}]}"#.to_owned(),
        format!(r#"{{"playerCertificateKeys":[{many}]}}"#),
    ] {
        assert!(certificate_keys(&text).is_err(), "{text}");
    }
}

#[test]
fn a_read_is_retried_with_growing_waits_until_the_first_success() {
    let mut schedule = Schedule::default();
    let minutes = |d: Duration| d.as_secs() / 60;
    let waits: Vec<u64> = (0..8).map(|_| minutes(schedule.next(false))).collect();
    assert_eq!(waits, [5, 10, 20, 40, 80, 160, 320, 320]);
    assert_eq!(schedule.next(true), DAY);
    assert_eq!(schedule.next(false), DAY);
}

/// A service that answers the discovery document and the keys.
async fn stub() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let url = format!("{base}/discovery");
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            let read = stream.read(&mut request).await.unwrap();
            let body = if request.get(..read).unwrap().starts_with(b"GET /keys ") {
                r#"{"playerCertificateKeys":[{"publicKey":"AQID"}]}"#.to_owned()
            } else {
                format!(
                    r#"{{"discovery":{{"authentication":{{"endpoints":{{"getPublicKeys":{{"uri":"{base}/keys"}}}}}}}}}}"#
                )
            };
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    url
}

#[tokio::test]
async fn the_refresh_shares_the_keys_of_the_service_with_every_clone() {
    let (url, clock) = (stub().await, Arc::new(SystemClock));
    let service = SessionService::new(&url, Duration::from_secs(5), clock).unwrap();
    let keys = ServiceKeys::default();
    assert!(keys.current().is_empty());
    let shared = keys.clone();
    let task = tokio::spawn(async move { shared.refresh(&service).await });
    tokio::time::timeout(Duration::from_secs(10), async {
        while keys.current().is_empty() {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(*keys.current(), [vec![1, 2, 3]]);
    task.abort();
}
