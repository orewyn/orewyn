//! The outbox of a game instance: what it writes to the service instance
//! arrives once and in order, also over a link that is cut again and again.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use orewyn::instance::{Delivery, Service};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection as _, SqliteConnection};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

use super::service::{cluster, service_config, start_game};

const WAIT: Duration = Duration::from_secs(120);

const WRITES: u32 = 1_000;

/// The value of write `n`: its number, then filler so that cuts fall inside it.
fn value(n: u32) -> Vec<u8> {
    let mut value = n.to_le_bytes().to_vec();
    value.resize(200, 0);
    value
}

/// Forwards to `target`, and cuts each connection after a random number of
/// bytes. The count is of the connections so far.
async fn cutting_link(target: SocketAddr) -> (SocketAddr, Arc<AtomicUsize>) {
    let links = Arc::new(AtomicUsize::new(0));
    let made = Arc::clone(&links);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (game, _) = listener.accept().await.unwrap();
            made.fetch_add(1, Ordering::Relaxed);
            let service = TcpStream::connect(target).await.unwrap();
            let mut random = [0; 8];
            aws_lc_rs::rand::fill(&mut random).unwrap();
            let random = u64::from_le_bytes(random);
            // Room for the handshake and more than the writes on the way at once,
            // so that some answers come back and the outbox moves on.
            let budget = 24_000 + usize::try_from(random % 24_000).unwrap();
            tokio::spawn(forward(game, service, budget));
        }
    });
    (address, links)
}

/// Both ways, until `budget` bytes have passed. Dropping the streams cuts them.
async fn forward(mut game: TcpStream, mut service: TcpStream, mut budget: usize) {
    let (mut from_game, mut from_service) = ([0; 512], [0; 512]);
    while budget > 0 {
        let moved = tokio::select! {
            n = game.read(&mut from_game) => match n {
                Ok(n) if n > 0 && service.write_all(&from_game[..n]).await.is_ok() => n,
                _ => return,
            },
            n = service.read(&mut from_service) => match n {
                Ok(n) if n > 0 && game.write_all(&from_service[..n]).await.is_ok() => n,
                _ => return,
            },
        };
        budget = budget.saturating_sub(moved);
    }
}

/// Opens the file of a running service, to watch what it writes.
async fn open_database(dir: &Path) -> SqliteConnection {
    let options = SqliteConnectOptions::new()
        .filename(dir.join("service.db"))
        .busy_timeout(WAIT);
    SqliteConnection::connect_with(&options).await.unwrap()
}

/// Notes every value of a player's key that the service stores, in order: the
/// game instance writes keys of its own over the same link.
async fn log_writes(database: &mut SqliteConnection) {
    for statement in [
        "CREATE TABLE log (n INTEGER PRIMARY KEY, value BLOB NOT NULL)",
        "CREATE TRIGGER added AFTER INSERT ON storage \
         WHEN new.key LIKE 'player-%' BEGIN INSERT INTO log (value) VALUES (new.value); END",
        "CREATE TRIGGER changed AFTER UPDATE ON storage \
         WHEN new.key LIKE 'player-%' BEGIN INSERT INTO log (value) VALUES (new.value); END",
    ] {
        sqlx::query(statement)
            .execute(&mut *database)
            .await
            .unwrap();
    }
}

async fn all_written(deliveries: Vec<Delivery>) {
    for delivery in deliveries {
        let written = tokio::time::timeout(WAIT, delivery.written()).await;
        assert!(written.unwrap().unwrap());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn writes_over_a_cut_link_arrive_once_and_in_order() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let mut database = open_database(dir.path()).await;
    log_writes(&mut database).await;
    let (link, links) = cutting_link(service.local_addr()).await;
    let game = start_game(dir.path(), &link.to_string()).await;
    let outbox = game.outbox().unwrap();

    let mut deliveries = Vec::new();
    for n in 0..WRITES {
        let key = format!("player-{}", n % 4);
        deliveries.push(outbox.put(&key, 0, &value(n)).await.unwrap());
    }
    let stale = outbox.put("player-0", 1, b"old").await.unwrap();
    all_written(deliveries).await;
    let written = tokio::time::timeout(WAIT, stale.written()).await;
    assert!(
        !written.unwrap().unwrap(),
        "an epoch of no claim is refused"
    );

    let log: Vec<Vec<u8>> = sqlx::query_scalar("SELECT value FROM log ORDER BY n")
        .fetch_all(&mut database)
        .await
        .unwrap();
    let numbers: Vec<u32> = log
        .iter()
        .map(|value| u32::from_le_bytes(*value.first_chunk().unwrap()))
        .collect();
    assert_eq!(numbers, (0..WRITES).collect::<Vec<_>>());
    let links = links.load(Ordering::Relaxed);
    assert!(links > 3, "the link was cut only {links} times");
    game.shutdown().await;
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_writes_survive_a_restart_of_the_game_instance() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    // Nothing answers here until the service starts.
    let address = {
        let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
        free.local_addr().unwrap().to_string()
    };
    let game = start_game(dir.path(), &address).await;
    let outbox = game.outbox().unwrap();
    assert!(outbox.put("a", 0, b"").await.is_err());
    assert!(outbox.put("", 0, b"x").await.is_err());
    let first = outbox.put("a", 0, b"one").await.unwrap();
    game.shutdown().await;
    let stopped = tokio::time::timeout(WAIT, first.written()).await.unwrap();
    assert!(stopped.is_err(), "no answer came");

    let game = start_game(dir.path(), &address).await;
    let second = game.outbox().unwrap().put("a", 0, b"two").await.unwrap();
    let service = Service::start(&service_config(dir.path(), &address))
        .await
        .unwrap();
    all_written(vec![second]).await;
    let values: Vec<Vec<u8>> = sqlx::query_scalar("SELECT value FROM storage WHERE key = 'a'")
        .fetch_all(&mut open_database(dir.path()).await)
        .await
        .unwrap();
    assert_eq!(values, [b"two".to_vec()]);
    game.shutdown().await;
    service.shutdown().await;
}
