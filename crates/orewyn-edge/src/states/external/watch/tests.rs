use super::*;
use crate::edge::io::payload as frame;
use crate::protocol::{BoundedString, Identifier, RestBytes};

fn command(line: &str) -> Vec<u8> {
    frame(&play::serverbound::ChatCommand {
        command: BoundedString::truncated(line),
    })
}

#[test]
fn the_channel_of_the_proxy_is_read_from_the_instance_and_kept_from_the_client() {
    let (mut watch, mut info) = (Watch::default(), ClientInfo::default());
    let done = frame(&configuration::serverbound::FinishConfiguration);
    assert!(watch.client_sent(&done, 0, &mut info).is_none());

    let sent = |channel: &str, data: &[u8]| {
        frame(&play::clientbound::CustomPayload {
            channel: Identifier::new(channel).unwrap(),
            data: RestBytes::new(data.to_vec()).unwrap(),
        })
    };
    let connect = b"\0\x07Connect\0\x05lobby";
    let said = watch.instance_sent(&sent(bungee::CHANNEL, connect));
    assert!(matches!(said, Some(Said::Instance(name)) if name == "lobby"));
    // Another message, one that is cut off and no message at all.
    for data in [&b"\0\x0aGetServers"[..], &connect[..10], b""] {
        let said = watch.instance_sent(&sent(bungee::CHANNEL, data));
        assert!(matches!(said, Some(Said::Nothing)));
    }
    assert!(watch.instance_sent(&sent("acme:hello", connect)).is_none());

    let forged = frame(&play::serverbound::CustomPayload {
        channel: Identifier::new(bungee::CHANNEL).unwrap(),
        data: RestBytes::new(connect.to_vec()).unwrap(),
    });
    let said = watch.client_sent(&forged, 4, &mut info);
    assert!(matches!(said, Some(Said::Nothing)));
}

#[test]
fn only_an_operator_in_play_moves_with_the_command() {
    let (mut watch, mut info) = (Watch::default(), ClientInfo::default());
    let done = frame(&configuration::serverbound::FinishConfiguration);
    assert!(watch.client_sent(&done, 4, &mut info).is_none());
    assert!(watch.in_play());

    for (line, level) in [("instance lobby", 1), ("instance a b", 4), ("list", 4)] {
        assert!(
            watch
                .client_sent(&command(line), level, &mut info)
                .is_none()
        );
    }
    let said = watch.client_sent(&command("instance lobby"), 2, &mut info);
    assert!(matches!(said, Some(Said::Instance(name)) if name == "lobby"));

    // Inside a bundle the client takes no move.
    let delimiter = frame(&play::clientbound::BundleDelimiter);
    watch.instance_sent(&delimiter);
    assert!(!watch.movable());
    watch.instance_sent(&delimiter);
    assert!(watch.movable());

    // The instance reconfigures the client: no move until it is back.
    watch.instance_sent(&frame(&play::clientbound::StartConfiguration));
    assert!(!watch.in_play());
    let ack = frame(&play::serverbound::ConfigurationAcknowledged);
    assert!(watch.client_sent(&ack, 4, &mut info).is_none());
    assert!(watch.client_sent(&done, 4, &mut info).is_none());
    assert!(watch.in_play());
}

#[test]
fn a_goodbye_fits_the_state_that_the_client_reads_in() {
    let (mut watch, mut info) = (Watch::default(), ClientInfo::default());
    let configuring = |watch: &Watch| watch.goodbye("why") == [configuration_goodbye("why")];
    let done = frame(&configuration::serverbound::FinishConfiguration);
    assert!(configuring(&watch));

    // The client reads play packets from the instance's finish on, before it
    // has answered.
    watch.instance_sent(&frame(&configuration::clientbound::FinishConfiguration));
    assert_eq!(watch.goodbye("why"), [play_goodbye("why")]);
    watch.client_sent(&done, 0, &mut info);
    assert_eq!(watch.goodbye("why"), [play_goodbye("why")]);

    // A client holds a bundle back until it ends.
    let delimiter = frame(&play::clientbound::BundleDelimiter);
    watch.instance_sent(&delimiter);
    assert_eq!(
        watch.goodbye("why"),
        [delimiter.clone(), play_goodbye("why")]
    );
    watch.instance_sent(&delimiter);

    // Sent back to configuration, it reads configuration packets at once.
    watch.instance_sent(&frame(&play::clientbound::StartConfiguration));
    assert!(configuring(&watch));
    let ack = frame(&play::serverbound::ConfigurationAcknowledged);
    watch.client_sent(&ack, 0, &mut info);
    assert!(configuring(&watch));
}

fn configuration_goodbye(key: &str) -> Vec<u8> {
    let reason = TextComponent::translated(key);
    frame(&configuration::clientbound::Disconnect { reason })
}

fn play_goodbye(key: &str) -> Vec<u8> {
    let reason = TextComponent::translated(key);
    frame(&play::clientbound::Disconnect { reason })
}
