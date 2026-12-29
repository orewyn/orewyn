use aws_lc_rs::encoding::{AsDer as _, PublicKeyX509Der};
use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::rsa::{KeyPair, KeySize};
use aws_lc_rs::signature::{KeyPair as _, RSA_PKCS1_SHA256};
use uuid::Uuid;

use super::{Body, Chain, ChatError, ChatSession, Link, Signature};
use crate::auth::chat::signed_data;

const SENDER: Uuid = Uuid::from_u128(1);
const SESSION: Uuid = Uuid::from_u128(2);
const EXPIRES_AT: i64 = 1_000_000;

struct Player(KeyPair);

impl Player {
    fn new() -> Self {
        Self(KeyPair::generate(KeySize::Rsa2048).unwrap())
    }

    fn chain(&self) -> Chain {
        let der: PublicKeyX509Der<'_> = self.0.public_key().as_der().unwrap();
        let session = ChatSession {
            id: SESSION,
            expires_at: EXPIRES_AT,
            key: der.as_ref().to_vec(),
        };
        Chain::new(SENDER, session)
    }

    fn sign(&self, index: i32, body: &Body<'_>) -> Signature {
        let link = Link {
            sender: SENDER,
            session: SESSION,
            index,
        };
        let data = signed_data(&link, body);
        let mut signature = [0; 256];
        self.0
            .sign(
                &RSA_PKCS1_SHA256,
                &SystemRandom::new(),
                &data,
                &mut signature,
            )
            .unwrap();
        signature
    }
}

fn body(timestamp: i64) -> Body<'static> {
    Body {
        timestamp,
        salt: 9,
        content: "hello",
        last_seen: &[],
    }
}

#[test]
fn signed_messages_take_the_places_of_the_chain_in_order() {
    let player = Player::new();
    let mut chain = player.chain();
    for (index, time) in [(0, 10), (1, 10), (2, 11)] {
        let signature = player.sign(index, &body(time));
        assert_eq!(chain.unpack(0, Some(&signature), &body(time)), Ok(index));
    }
}

#[test]
fn a_missing_signature_or_an_expired_key_does_not_break_the_chain() {
    let player = Player::new();
    let mut chain = player.chain();
    let signature = player.sign(0, &body(10));
    assert_eq!(
        chain.unpack(0, None, &body(10)),
        Err(ChatError::MissingSignature)
    );
    assert_eq!(
        chain.unpack(EXPIRES_AT + 1, Some(&signature), &body(10)),
        Err(ChatError::ExpiredKey)
    );
    assert_eq!(chain.unpack(EXPIRES_AT, Some(&signature), &body(10)), Ok(0));
}

#[test]
fn a_message_older_than_the_last_breaks_the_chain() {
    let player = Player::new();
    let mut chain = player.chain();
    let first = player.sign(0, &body(10));
    assert_eq!(chain.unpack(0, Some(&first), &body(10)), Ok(0));
    let older = player.sign(1, &body(9));
    assert_eq!(
        chain.unpack(0, Some(&older), &body(9)),
        Err(ChatError::OutOfOrder)
    );
    let newer = player.sign(1, &body(11));
    assert_eq!(
        chain.unpack(0, Some(&newer), &body(11)),
        Err(ChatError::ChainBroken)
    );
}

#[test]
fn a_bad_signature_breaks_the_chain() {
    let player = Player::new();
    let mut chain = player.chain();
    let wrong_place = player.sign(1, &body(10));
    assert_eq!(
        chain.unpack(0, Some(&wrong_place), &body(10)),
        Err(ChatError::InvalidSignature)
    );
    let right = player.sign(0, &body(10));
    assert_eq!(
        chain.unpack(0, Some(&right), &body(10)),
        Err(ChatError::ChainBroken)
    );
}

#[test]
fn a_time_before_1970_is_out_of_order_from_the_start() {
    let player = Player::new();
    let mut chain = player.chain();
    let signature = player.sign(0, &body(-1));
    assert_eq!(
        chain.unpack(0, Some(&signature), &body(-1)),
        Err(ChatError::OutOfOrder)
    );
}

#[test]
fn the_chain_ends_after_the_last_index_and_can_be_broken() {
    let player = Player::new();
    let mut chain = player.chain();
    chain.next = i32::MAX;
    let last = player.sign(i32::MAX, &body(10));
    assert_eq!(chain.unpack(0, Some(&last), &body(10)), Ok(i32::MAX));
    assert_eq!(
        chain.unpack(0, Some(&last), &body(10)),
        Err(ChatError::ChainBroken)
    );
    let mut chain = player.chain();
    chain.break_chain();
    assert_eq!(
        chain.unpack(0, Some(&last), &body(10)),
        Err(ChatError::ChainBroken)
    );
}

#[test]
fn each_error_names_its_translation() {
    for (error, key) in [
        (ChatError::MissingSignature, "missingProfileKey"),
        (ChatError::ExpiredKey, "expiredProfileKey"),
        (ChatError::ChainBroken, "chain_broken"),
        (ChatError::OutOfOrder, "out_of_order_chat"),
        (ChatError::InvalidSignature, "invalid_signature"),
    ] {
        assert_eq!(error.translation_key(), format!("chat.disabled.{key}"));
    }
}
