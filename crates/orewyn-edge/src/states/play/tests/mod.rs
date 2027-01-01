//! What a client gets when a connection ends before it has joined the world.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::SystemTime;

use orewyn_model::clock::ManualClock;

use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;

use super::*;
use crate::edge::context::{Auth, EdgeSettings};
use crate::edge::io::payload;
use crate::edge::states::world::component;
use crate::model::{
    ClientInfo, LiveTags, Message, RegistrySync, Spawns, Text, WorldSet, edge_channel,
};
use crate::net::{Connection, ConnectionConfig};
use crate::protocol::generated::play::clientbound::Disconnect;
use crate::protocol::{TextComponent, Uuid};

/// Enough that a random choice between two ready branches shows.
const TIMES: u32 = 32;

pub(crate) fn context() -> EdgeContext {
    let settings = EdgeSettings {
        favicon: None,
        handshake_timeout: Duration::from_secs(5),
        pre_play_timeout: Duration::from_secs(5),
        max_logins_per_address_per_minute: 1,
        max_packets_per_second: 100,
        chat_spam_threshold_seconds: 10,
        command_spam_threshold_seconds: 10,
        compression: None,
        server_links: Vec::new(),
        code_of_conduct: None,
        resource_pack: None,
        worlds: WorldSet::default(),
        dimension_types: BTreeMap::default(),
        keep_alive_interval: Duration::from_secs(5),
        keep_alive_timeout: Duration::from_secs(5),
        view_distance: None,
        simulation_distance: None,
        blocks: None,
        access: Arc::default(),
        spawns: Spawns::default(),
        tags: LiveTags::default(),
        player_type: 0,
        statistics: Arc::default(),
        chat: None,
    };
    let dimensions = vec!["minecraft:overworld".to_owned()];
    let registries = RegistrySync {
        registries: vec![("minecraft:dimension_type".to_owned(), dimensions)],
        ..RegistrySync::default()
    };
    let (link, _events) = edge_channel(1, 1, Duration::ZERO);
    let shutdown = CancellationToken::new();
    EdgeContext::new(
        settings,
        Auth::Offline,
        link,
        Uuid::nil(),
        &registries,
        (shutdown, ManualClock::new(SystemTime::UNIX_EPOCH)),
    )
    .unwrap()
}

/// Runs a connection whose queue holds `queued` and is closed, and returns the last packet
/// that its client got before the connection closed.
async fn last_packet(
    ctx: &EdgeContext,
    queued: Option<PlayerCommand>,
    replaced: CancellationToken,
) -> Option<Vec<u8>> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let (server, peer) = accepted.unwrap();
    let mut client = Connection::new(client.unwrap(), addr, ConnectionConfig::default());
    let server = Connection::new(server, peer, ConnectionConfig::default());
    let (queue, commands) = mpsc::channel(1);
    if let Some(command) = queued {
        queue.try_send(command).unwrap();
    }
    drop(queue);
    let profile = Profile {
        id: Uuid::from_u128(7),
        name: "Twin".to_owned(),
        properties: Vec::new(),
    };
    let mut connection = ConnectionInfo {
        protocol: 0,
        host: String::new(),
        port: 0,
        remote_ip: peer.ip(),
        client: ClientInfo::default(),
        operator: 0,
    };
    let play = async move {
        let (_ask, mut asked) = mpsc::channel(1);
        let mut io = Io::carried(server);
        let end = End {
            commands,
            replaced,
            handover: None,
            asked: &mut asked,
        };
        let result = run(&mut io, ctx, &profile, end, &mut connection, 1).await;
        assert!(result.is_err(), "an ended connection does not move");
    };
    // The client closes once it has read everything, so that the connection does not linger.
    let read = async move {
        let mut last = None;
        while let Ok(frame) = client.read_frame().await {
            last = Some(frame);
        }
        last
    };
    tokio::join!(play, read).1
}

/// The token of a connection that another login replaced.
fn replaced() -> CancellationToken {
    let token = CancellationToken::new();
    token.cancel();
    token
}

fn duplicate_login() -> Vec<u8> {
    payload(&Disconnect {
        reason: TextComponent::translated("multiplayer.disconnect.duplicate_login"),
    })
}

#[tokio::test]
async fn a_replaced_connection_is_told_why_when_its_queue_closed_too() {
    let ctx = context();
    let taken = PlayerCommand::Combat(CombatCommand::LastDeath(None));
    for attempt in 0..TIMES {
        let last = last_packet(&ctx, Some(taken.clone()), replaced()).await;
        assert_eq!(last, Some(duplicate_login()), "attempt {attempt}");
    }
}

#[tokio::test]
async fn a_connection_replaced_before_the_kernel_took_it_is_told_why() {
    let last = last_packet(&context(), None, replaced()).await;
    assert_eq!(last, Some(duplicate_login()));
}

#[tokio::test]
async fn a_kick_as_the_first_command_tells_the_client_why() {
    let kick = PlayerCommand::Kick(Text::plain("over there"));
    let last = last_packet(&context(), Some(kick), CancellationToken::new()).await;
    let reason = component(&Text::plain("over there")).unwrap();
    assert_eq!(last, Some(payload(&Disconnect { reason })));
}

#[tokio::test]
async fn a_disconnect_as_the_first_command_tells_the_client_why() {
    let disconnect = PlayerCommand::Disconnect(Message::key("multiplayer.disconnect.kicked"));
    let last = last_packet(&context(), Some(disconnect), CancellationToken::new()).await;
    let reason = TextComponent::translated("multiplayer.disconnect.kicked");
    assert_eq!(last, Some(payload(&Disconnect { reason })));
}
