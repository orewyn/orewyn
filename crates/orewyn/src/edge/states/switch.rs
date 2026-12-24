//! Moving a player of a proxy to another game instance on the same connection:
//! the client is asked for the cookies that the new instance wants, that
//! instance is asked to take the player, and then the client goes back to
//! configuration, which makes it forget the world that it was in
//! ([ADR i0268](../../../../docs/adr/i0268-switching-instances.md)).

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::model::{ClientInfo, ConnectionInfo, LoginDecision, LoginRequest, PlayerProfile, Text};
use crate::net::auth::session::Profile;
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::{CookieRequest, StartConfiguration};
use crate::protocol::generated::play::serverbound::CookieResponse;
use crate::protocol::{Identifier, marker};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, frame_limit};
use crate::edge::rate::PacketBudget;
use crate::edge::states::control::Control;
use crate::edge::states::login::LoginSlot;
use crate::edge::states::{budget, client_info, configuration, world};

/// Where the player goes: the edge of a game instance that accepted them.
pub(crate) struct Next {
    pub(crate) ctx: Arc<EdgeContext>,
    /// Gives the place back if the player does not get there.
    pub(crate) slot: LoginSlot,
}

/// A cookie that the client answered with: its name and, if the client has
/// it, its bytes.
type Cookie = (String, Option<Vec<u8>>);

/// A move that waits for the client's cookies and the game instance's answer.
/// The wait is a task of its own: when the connection ends first, the task
/// still takes the answer and drops it, which gives an accepted player's
/// place back.
pub(crate) struct Switching {
    /// Takes the client's answers to the cookie requests.
    cookies: mpsc::Sender<Cookie>,
    next: JoinHandle<Result<Next, Text>>,
}

impl Switching {
    /// Passes on a `cookie_response`. One that nothing asked for is dropped.
    pub(super) fn cookie(&self, answer: &CookieResponse) {
        let payload = answer.payload.as_ref().map(|p| p.to_vec());
        // Only a client that sends more than it was asked for fills the queue.
        let _ = self.cookies.try_send((answer.key.to_string(), payload));
    }
}

/// Asks the game instance `name` to take the player, after the client gave
/// the cookies that it wants. The player plays on until it answers. A second
/// ask meanwhile is dropped.
pub(super) async fn ask(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    switching: &mut Option<Switching>,
    name: &str,
    (profile, connection): (&Profile, &ConnectionInfo),
) -> Result<(), EdgeError> {
    if switching.is_some() {
        return Ok(());
    }
    let why = match ctx.shared.game(name) {
        None => format!("There is no instance named {name} to move to."),
        Some(next) if std::ptr::eq(next.as_ref(), ctx) => format!("You are already on {name}."),
        Some(next) => {
            let mut asked = Vec::new();
            for name in next.link.wanted_cookies().iter() {
                if let Ok(key) = Identifier::new(name) {
                    io.send(&CookieRequest { key }).await?;
                    asked.push(name.clone());
                }
            }
            let (cookies, answers) = mpsc::channel(asked.len().max(1));
            let uuid = profile.id;
            let mut request = LoginRequest {
                profile: PlayerProfile {
                    uuid,
                    name: profile.name.clone(),
                },
                connection: connection.clone(),
                cookies: Vec::new(),
            };
            let timeout = ctx.settings.handshake_timeout;
            let task = tokio::spawn(async move {
                request.cookies = collect(answers, asked, timeout).await?;
                match next.link.login(request).await {
                    LoginDecision::Allow | LoginDecision::Route(_) => {
                        let slot = LoginSlot::new(&next.link, uuid);
                        Ok(Next { ctx: next, slot })
                    }
                    LoginDecision::Refuse(reason) => Err(reason),
                }
            });
            *switching = Some(Switching {
                cookies,
                next: task,
            });
            return Ok(());
        }
    };
    world::message(io, &Text::plain(why)).await
}

/// The cookies of `asked` that the client has, once it answered for each.
async fn collect(
    mut answers: mpsc::Receiver<Cookie>,
    mut asked: Vec<String>,
    within: Duration,
) -> Result<Vec<(String, Vec<u8>)>, Text> {
    let mut found = Vec::new();
    let all = async {
        while !asked.is_empty() {
            let (name, payload) = answers.recv().await?;
            if let Some(at) = asked.iter().position(|a| *a == name) {
                asked.swap_remove(at);
                found.extend(payload.map(|p| (name, p)));
            }
        }
        Some(())
    };
    match tokio::time::timeout(within, all).await {
        Ok(Some(())) => Ok(found),
        _ => Err(Text::plain("Your client did not answer, so you stay here.")),
    }
}

/// The answer of the pending ask. Call it only while there is one.
pub(super) async fn answer(switching: &mut Option<Switching>) -> Result<Next, Text> {
    match switching {
        Some(asked) => (&mut asked.next)
            .await
            .unwrap_or_else(|_| Err(Text::plain("You could not be moved."))),
        None => std::future::pending().await,
    }
}

/// Acts on the answer: a refused player hears why and stays.
pub(super) async fn take(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    control: &mut Control,
    answer: Result<Next, Text>,
) -> Result<Option<Next>, EdgeError> {
    match answer {
        Ok(next) => {
            // Its link may have ended since it answered.
            if !ctx.shared.is_linked(&next.ctx) {
                let why = Text::plain("The instance that you were moving to is gone.");
                return world::message(io, &why).await.map(|()| None);
            }
            control.leave(io).await?;
            Ok(Some(next))
        }
        Err(reason) => world::message(io, &reason).await.map(|()| None),
    }
}

/// Takes the client from play through configuration with the new game
/// instance's registries, and back to play.
pub(crate) async fn reconfigure(
    mut io: Io<marker::Play>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<Io<marker::Play>, EdgeError> {
    io.send(&StartConfiguration).await?;
    acknowledged(&mut io, ctx, info).await?;
    let io = io.into_state(frame_limit::CONFIGURATION);
    let io = configuration::begin(io, ctx, info).await?;
    configuration::finish(io, ctx, info).await
}

/// Reads play packets until the client has left play. What they say about the
/// world is for the old one; what they say about the client still counts, as it
/// does not say it again.
async fn acknowledged(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    info: &mut ClientInfo,
) -> Result<(), EdgeError> {
    let timeout = ctx.settings.handshake_timeout;
    let per_second = ctx.settings.max_packets_per_second;
    let mut rate = PacketBudget::new(per_second, Instant::now());
    loop {
        let packet = io
            .recv(timeout, "configuration_acknowledged", budget::decode)
            .await?;
        if !rate.take(Instant::now()) {
            return Err(EdgeError::Flood { per_second });
        }
        match packet {
            Serverbound::ConfigurationAcknowledged(_) => return Ok(()),
            Serverbound::ClientInformation(c) => client_info::options(info, &c.information),
            Serverbound::CustomPayload(p) => {
                client_info::payload(info, p.channel.as_str(), &p.data);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_move_waits_for_each_cookie_that_it_asked_for_and_not_forever() {
        let (answers, queue) = mpsc::channel(4);
        let asked = vec!["test:a".to_owned(), "test:b".to_owned()];
        for (name, payload) in [("test:b", None), ("test:c", Some(1)), ("test:a", Some(2))] {
            let payload = payload.map(|byte| vec![byte]);
            let _ = answers.send((name.to_owned(), payload)).await;
        }
        let got = collect(queue, asked.clone(), Duration::from_millis(100)).await;
        assert_eq!(got.ok(), Some(vec![("test:a".to_owned(), vec![2])]));

        // A client that stays silent: the sender is kept, so only time ends it.
        let (_silent, queue) = mpsc::channel(1);
        let got = collect(queue, asked, Duration::from_millis(100)).await;
        assert!(got.is_err());
    }
}
