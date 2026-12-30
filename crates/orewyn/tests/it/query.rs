//! The Query protocol, over UDP, against the recorded answers of the vanilla server.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use crate::common;
use orewyn::clock::ManualClock;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use serde_json::Value;
use tokio::net::UdpSocket;

const CASES: &str = include_str!("../query/cases.json");
const RECORDING: &str = include_str!("../query/recording.json");
/// Vanilla's defaults, as the recording has them.
const CONFIG: &str =
    "online-mode = false\nmotd = \"A Minecraft Server\"\n[query]\nenabled = true\n";

/// Waits this long for an answer before there is none.
const SILENCE: Duration = Duration::from_millis(500);

pub(crate) async fn socket(to: SocketAddr) -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    socket.connect(to).await.unwrap();
    socket
}

pub(crate) async fn ask(socket: &UdpSocket, datagram: &[u8]) -> Option<Vec<u8>> {
    socket.send(datagram).await.unwrap();
    let mut buffer = vec![0; 65_535];
    let received = tokio::time::timeout(SILENCE, socket.recv(&mut buffer)).await;
    let length = received.ok()?.unwrap();
    buffer.truncate(length);
    Some(buffer)
}

pub(crate) async fn token(socket: &UdpSocket) -> i32 {
    let answer = ask(socket, b"\xfe\xfd\x09\x01\x02\x03\x04").await.unwrap();
    let (head, digits) = answer.split_at(5);
    assert_eq!(head, b"\x09\x01\x02\x03\x04");
    let digits = digits.strip_suffix(b"\0").unwrap();
    std::str::from_utf8(digits).unwrap().parse().unwrap()
}

pub(crate) fn stat(token: i32, full: bool) -> Vec<u8> {
    let mut request = b"\xfe\xfd\x00\xff\x82\x03\xf4".to_vec();
    request.extend(token.to_be_bytes());
    if full {
        request.extend([0; 4]);
    }
    request
}

fn hex(text: &str) -> Vec<u8> {
    let byte = |at| u8::from_str_radix(&text[at..at + 2], 16).unwrap();
    (0..text.len()).step_by(2).map(byte).collect()
}

fn replace(bytes: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let Some(at) = bytes.windows(from.len()).position(|w| w == from) else {
        return bytes.to_vec();
    };
    [&bytes[..at], to, &bytes[at + from.len()..]].concat()
}

/// The recorded answer with the values that must differ: the world and the game port.
fn expected(vanilla: &[u8], instance: &Instance) -> Vec<u8> {
    let port = instance.local_addr().port();
    let text = format!("hostport\0{port}\0");
    let answer = replace(vanilla, b"map\0world\0", b"map\0orewyn:world\0");
    let answer = replace(&answer, b"SMP\0world\0", b"SMP\0orewyn:world\0");
    let answer = replace(&answer, b"hostport\x0025598\0", text.as_bytes());
    let basic = [&25_598_u16.to_le_bytes()[..], b"127.0.0.1\0"].concat();
    let ours = [&port.to_le_bytes()[..], b"127.0.0.1\0"].concat();
    replace(&answer, &basic, &ours)
}

#[tokio::test]
async fn the_answers_are_those_of_vanilla() {
    let instance = common::start(CONFIG).await;
    let socket = socket(instance.query_addr().expect("Query is on")).await;
    let token = token(&socket).await;
    let cases: Value = serde_json::from_str(CASES).unwrap();
    let recording: Value = serde_json::from_str(RECORDING).unwrap();
    let answers = recording["answers"].as_array().unwrap();
    assert_eq!(cases.as_array().unwrap().len(), answers.len());
    let hexed = |n: i32| format!("{:08x}", u32::from_be_bytes(n.to_be_bytes()));
    for (case, answer) in cases.as_array().unwrap().iter().zip(answers) {
        let send = case["send"]
            .as_str()
            .unwrap()
            .replace("{token}", &hexed(token))
            .replace("{wrong}", &hexed(token.wrapping_add(1)));
        let got = ask(&socket, &hex(&send)).await;
        let vanilla = answer.as_str().map(|a| expected(&hex(a), &instance));
        assert_eq!(got, vanilla, "{}", case["name"]);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn the_stats_name_the_players_and_a_token_belongs_to_one_socket() {
    let instance = common::start(CONFIG).await;
    let query = instance.query_addr().expect("Query is on");
    assert!(query.ip().is_loopback(), "localhost by default");
    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = player.login("Bo", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    player.configure(None).await.unwrap();
    player.join().await.unwrap();

    let asker = socket(query).await;
    let token = token(&asker).await;
    let full = ask(&asker, &stat(token, true)).await.unwrap();
    assert!(
        full.starts_with(b"\x00\xff\x82\x03\xf4splitnum\0"),
        "{full:?}"
    );
    assert!(full.ends_with(b"\x01player_\0\0Bo\0\0"), "{full:?}");
    assert!(String::from_utf8_lossy(&full).contains("numplayers\x001\0"));

    let other = socket(query).await;
    assert_eq!(ask(&other, &stat(token, false)).await, None);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_full_stat_is_kept_for_five_seconds_of_the_instances_clock() {
    let clock = ManualClock::new(SystemTime::UNIX_EPOCH);
    let instance = common::start_on(CONFIG, Arc::<ManualClock>::clone(&clock)).await;
    let asker = socket(instance.query_addr().expect("Query is on")).await;
    let token = token(&asker).await;
    let empty = ask(&asker, &stat(token, true)).await.unwrap();
    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    player.join_offline("Bo").await.unwrap();

    assert_eq!(ask(&asker, &stat(token, true)).await.unwrap(), empty);
    clock.advance(Duration::from_secs(5));
    let full = ask(&asker, &stat(token, true)).await.unwrap();
    assert!(full.ends_with(b"\x01player_\0\0Bo\0\0"), "{full:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn nothing_listens_unless_query_is_on() {
    let instance = common::start("").await;
    assert_eq!(instance.query_addr(), None);
    instance.shutdown().await;
}
