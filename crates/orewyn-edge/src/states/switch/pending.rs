//! A move that is asked for and not yet answered.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::Next;
use crate::edge::context::EdgeContext;
use crate::edge::shared::Shared;
use crate::edge::states::external;
use crate::edge::states::login::LoginSlot;
use crate::model::{
    ConnectionInfo, EdgeLink, LoginDecision, LoginRequest, PlayerProfile, SwitchRequest, Text,
    Transition,
};
use crate::net::auth::session::Profile;
use crate::protocol::Identifier;
use crate::protocol::generated::play::clientbound::CookieRequest;
use crate::protocol::generated::play::serverbound::CookieResponse;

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
    /// The names of the cookies that the client was asked for.
    asked: Vec<String>,
    pub(super) next: JoinHandle<Result<Next, Text>>,
}

impl Switching {
    /// Passes on a `cookie_response`. Returns whether it answers a request of
    /// this move; another one is not for the move.
    pub(in crate::states) fn cookie(&self, answer: &CookieResponse) -> bool {
        let key = answer.key.to_string();
        if !self.asked.contains(&key) {
            return false;
        }
        let payload = answer.payload.as_ref().map(|p| p.to_vec());
        // Only a client that sends more than it was asked for fills the queue.
        let _ = self.cookies.try_send((key, payload));
        true
    }

    /// The cookies to ask the client for.
    pub(in crate::states) fn requests(&self) -> impl Iterator<Item = CookieRequest> {
        self.asked.iter().filter_map(|name| {
            let key = Identifier::new(name).ok()?;
            Some(CookieRequest { key })
        })
    }
}

/// Asks the instance `name` to take the player, who is on `here` and plays on
/// until it answers. The caller asks the client for
/// [`Switching::requests`]. An error is what the player is told.
pub(in crate::states) fn start(
    ctx: &EdgeContext,
    here: Option<&str>,
    name: &str,
    profile: &Profile,
    connection: &ConnectionInfo,
) -> Result<Switching, Text> {
    let shared: &Shared = &ctx.shared;
    if here == Some(name) {
        return Err(Text::plain(format!("You are already on {name}.")));
    }
    let timeout = ctx.settings.handshake_timeout;
    let (profile, connection) = (profile.clone(), connection.clone());
    if let Some(next) = shared.game(name) {
        // A player of an external instance is configured again.
        let from = ctx.game.as_deref().filter(|game| Some(*game) == here);
        let offer = shared.proxy().zip(from).map(|(proxy, from)| Offer {
            proxy: proxy.clone(),
            from: from.to_owned(),
            to: name.to_owned(),
            same_registries: ctx.same_registries(&next),
        });
        let asked: Vec<String> = next.link.wanted_cookies().iter().cloned().collect();
        let (cookies, answers) = mpsc::channel(asked.len().max(1));
        let task = tokio::spawn(game(
            next,
            profile,
            connection,
            answers,
            asked.clone(),
            timeout,
            offer,
        ));
        return Ok(Switching {
            cookies,
            asked,
            next: task,
        });
    }
    let Some(target) = shared.external(name).cloned() else {
        let why = format!("There is no instance named {name} to move to.");
        return Err(Text::plain(why));
    };
    let name = name.to_owned();
    let task = tokio::spawn(async move {
        external::log_in(name, &target, &profile, &connection, timeout)
            .await
            .map(|there| Next::External(Box::new(there)))
    });
    let (cookies, _) = mpsc::channel(1);
    Ok(Switching {
        cookies,
        asked: Vec::new(),
        next: task,
    })
}

/// The move as the plugins of the proxy are asked about it.
struct Offer {
    proxy: EdgeLink,
    from: String,
    to: String,
    same_registries: bool,
}

impl Offer {
    /// What the plugins of the proxy make of the move. A seamless one needs
    /// the registry data that the client has.
    async fn ask(self, profile: PlayerProfile) -> Transition {
        let request = SwitchRequest {
            profile,
            from: self.from,
            to: self.to,
            same_registries: self.same_registries,
        };
        match self.proxy.switching(request).await {
            Transition::Seamless if !self.same_registries => Transition::Screen,
            transition => transition,
        }
    }
}

/// Raises the login of a game instance, with the cookies that it wants.
async fn game(
    next: Arc<EdgeContext>,
    profile: Profile,
    connection: ConnectionInfo,
    answers: mpsc::Receiver<Cookie>,
    asked: Vec<String>,
    timeout: Duration,
    offer: Option<Offer>,
) -> Result<Next, Text> {
    let uuid = profile.id;
    let cookies = collect(answers, asked, timeout).await?;
    let player = PlayerProfile {
        uuid,
        name: profile.name,
    };
    let request = LoginRequest {
        profile: player.clone(),
        connection,
        cookies,
    };
    match next.link.login(request).await {
        LoginDecision::Allow | LoginDecision::Route(_) => {
            let slot = LoginSlot::new(&next.link, uuid);
            let transition = match offer {
                Some(offer) => offer.ask(player).await,
                None => Transition::Screen,
            };
            Ok(Next::Game {
                ctx: next,
                slot,
                transition,
            })
        }
        LoginDecision::Refuse(reason) => Err(reason),
    }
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
