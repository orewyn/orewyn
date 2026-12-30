//! Carries the packets of a player on an external instance both ways. The
//! proxy reads only the few that [`Watch`] names; each side compresses with
//! its own threshold.

use orewyn_model::clock::Clock;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::Relayed;
use super::watch::{Said, Watch};
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::{Io, payload};
use crate::edge::rate::PacketBudget;
use crate::edge::states::instance;
use crate::edge::states::switch::{self, Next, Switching};
use crate::edge::states::{commands, world};
use crate::model::{ConnectionInfo, Text};
use crate::net::Connection;
use crate::net::auth::session::Profile;
use crate::protocol::{Packet, marker};

/// The player whom the proxy carries.
pub(crate) struct Carried<'a> {
    pub(crate) profile: &'a Profile,
    /// Keeps what the client says about itself, for the next instance.
    pub(crate) connection: &'a mut ConnectionInfo,
    /// Cancelled when the player logs in again on another connection.
    pub(crate) replaced: CancellationToken,
    /// Where the proxy is asked to move the player, by `/instance`.
    pub(crate) asked: &'a mut mpsc::Receiver<String>,
}

/// Serves the player until a side closes, the player logs in again, the proxy
/// shuts down, or the player is to move: then this returns the client, still
/// in play, and where it goes.
pub(crate) async fn relay(
    relayed: Relayed,
    ctx: &Arc<EdgeContext>,
    mut player: Carried<'_>,
) -> Result<Option<(Io<marker::Play>, Next)>, EdgeError> {
    let Relayed {
        mut client,
        mut instance,
        name,
    } = relayed;
    let _online = ctx.shared.join();
    let replaced = player.replaced.clone();
    let mut watch = Watch::default();
    let result = tokio::select! {
        r = carry((&mut client, &mut instance), &mut watch, ctx, &name, &mut player) => r,
        () = replaced.cancelled() => {
            // A client that takes no more bytes is told nothing.
            for packet in watch.goodbye("multiplayer.disconnect.duplicate_login") {
                client.queue_frame(&packet);
            }
            Ok(None)
        }
        () = ctx.shutdown.cancelled() => Err(EdgeError::Shutdown),
    };
    match result {
        Ok(Some(next)) => {
            instance.shutdown().await;
            Ok(Some((Io::carried(client), next)))
        }
        end => {
            // What the instance said last, such as why it ends, still reaches the client.
            tokio::join!(client.shutdown_and_drain(), instance.shutdown());
            end.map(|_| None)
        }
    }
}

/// The bytes queued to a side that are written before more are read. A small
/// frame can unpack to megabytes, so a batch is bounded in bytes.
const BATCH: usize = 64 * 1024;

/// How long an instance that no longer takes packets has to say why.
const LAST_WORDS: Duration = Duration::from_secs(1);

/// Moves packets until a side fails or the player moves. A write that waits
/// holds back the reads, so a slow side slows the other down and nothing piles
/// up.
async fn carry(
    (client, instance): (&mut Connection, &mut Connection),
    watch: &mut Watch,
    ctx: &EdgeContext,
    name: &str,
    player: &mut Carried<'_>,
) -> Result<Option<Next>, EdgeError> {
    let mut budget = PacketBudget::new(ctx.settings.max_packets_per_second, ctx.clock.now());
    let mut switching: Option<Switching> = None;
    loop {
        // Where a side asked to move to.
        let mut told = None;
        tokio::select! {
            Some(to) = player.asked.recv() => told = Some(to),
            frame = client.read_frame() => {
                let counted = Some((&mut budget, &*ctx.clock));
                // What the proxy itself answers to the client.
                let mut answers = Vec::new();
                let sent = forward(frame?, client, instance, counted, |frame| {
                    match watch.client_sent(frame, &mut player.connection.client) {
                        Some(Said::Cookie(c)) => {
                            Pass::when(!switching.as_ref().is_some_and(|s| s.cookie(&c)))
                        }
                        Some(Said::Command(line)) => {
                            let answer = instance::run(ctx, player.profile.id, &line);
                            let answer = answer.map(|text| world::system_chat(&text));
                            Pass::answered(answer, &mut answers)
                        }
                        Some(Said::Suggest { id, line }) => {
                            let found = instance::complete(ctx, player.profile.id, &line);
                            let answer = found.map(|f| commands::suggestions_packet(id, &f));
                            Pass::answered(answer, &mut answers)
                        }
                        Some(_) => Pass::Stop,
                        None => Pass::On,
                    }
                })
                .await;
                for answer in answers {
                    client.write_frame(&answer).await?;
                }
                if let Err(e) = sent {
                    // An instance that kicks a player or stops closes while
                    // the client still sends: its reason is still to be read.
                    if matches!(e, EdgeError::Net(_)) {
                        let _ = tokio::time::timeout(LAST_WORDS, drain(instance, client)).await;
                    }
                    return Err(e);
                }
            }
            frame = instance.read_frame() => {
                forward(frame?, instance, client, None, |frame| match watch.instance_sent(frame) {
                    Some(Said::Instance(to)) => {
                        told.get_or_insert(to);
                        Pass::Stop
                    }
                    Some(Said::Tree(tree)) => instance::in_tree(ctx, player.profile.id, *tree)
                        .map_or(Pass::On, Pass::Instead),
                    Some(_) => Pass::Stop,
                    None => Pass::On,
                })
                .await?;
            }
            answer = switch::answer(&mut switching), if switching.is_some() && watch.movable() => {
                switching = None;
                match answer {
                    Ok(next) => return Ok(Some(next)),
                    Err(reason) => say(client, &reason).await?,
                }
            }
        }
        // A second ask while one is pending is dropped, and so is one whose
        // answer the client could no longer read.
        if let Some(to) = told.filter(|_| switching.is_none() && watch.in_play()) {
            switching = ask(client, ctx, (name, &to), player).await?;
        }
    }
}

/// Starts a move from the external instance `here`.
async fn ask(
    client: &mut Connection,
    ctx: &EdgeContext,
    (here, to): (&str, &str),
    player: &Carried<'_>,
) -> Result<Option<Switching>, EdgeError> {
    match switch::start(ctx, Some(here), to, player.profile, player.connection) {
        Ok(moving) => {
            for request in moving.requests() {
                client.write_frame(&payload(&request)).await?;
            }
            Ok(Some(moving))
        }
        Err(why) => say(client, &why).await.map(|()| None),
    }
}

/// Puts a message of the proxy into the chat of a client in play.
async fn say(client: &mut Connection, text: &Text) -> Result<(), EdgeError> {
    let packet = world::system_chat(text)?;
    client.write_frame(&payload(&packet)).await?;
    Ok(())
}

/// Carries what `from` still sends until it closes.
async fn drain(from: &mut Connection, to: &mut Connection) -> Result<(), EdgeError> {
    loop {
        let frame = from.read_frame().await?;
        forward(frame, from, to, None, |_| Pass::On).await?;
    }
}

/// What becomes of a frame that one side sent.
enum Pass {
    /// The other side gets it.
    On,
    /// It goes no further.
    Stop,
    /// The other side gets this one in its place.
    Instead(Vec<u8>),
}

impl Pass {
    const fn when(on: bool) -> Self {
        if on { Self::On } else { Self::Stop }
    }

    /// Keeps back a frame that the proxy has an `answer` to, which goes into
    /// `answers`. One that cannot be built is left out.
    fn answered<P: Packet>(
        answer: Option<Result<P, EdgeError>>,
        answers: &mut Vec<Vec<u8>>,
    ) -> Self {
        match answer {
            Some(answer) => {
                answers.extend(answer.ok().map(|a| payload(&a)));
                Self::Stop
            }
            None => Self::On,
        }
    }
}

/// Queues `first` and every frame that arrived with it, and writes them. A
/// frame that `carried` returns `false` for is the proxy's and goes no further.
async fn forward(
    first: Vec<u8>,
    from: &mut Connection,
    to: &mut Connection,
    mut budget: Option<(&mut PacketBudget, &dyn Clock)>,
    mut carried: impl FnMut(&[u8]) -> Pass,
) -> Result<(), EdgeError> {
    let mut frame = Some(first);
    while let Some(payload) = frame {
        if let Some((budget, clock)) = budget.as_mut()
            && !budget.take(clock.now())
        {
            return Err(EdgeError::Flood {
                per_second: budget.per_second(),
            });
        }
        let carried = match carried(&payload) {
            Pass::On => Some(payload),
            Pass::Stop => None,
            Pass::Instead(other) => Some(other),
        };
        if let Some(payload) = carried {
            if !to.can_frame(&payload) {
                return Err(EdgeError::Unexpected("a packet too long to carry"));
            }
            to.queue_frame(&payload);
            if to.queued() >= BATCH {
                to.flush().await?;
            }
        }
        frame = from.buffered_frame()?;
    }
    to.flush().await?;
    Ok(())
}
