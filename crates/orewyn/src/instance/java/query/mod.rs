//! Answers the vanilla Query protocol over UDP
//! ([ADR-0254](../../../../docs/adr/ADR-0254-the-query-listener.md)). The answers come from the
//! edge, so a request costs no tick.

mod limit;

use crate::clock::{self, Clock};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::edge::EdgeContext;
use crate::net::query::{self, Request, Stat, TOKEN_STEP_SECS, Tokens};
use crate::version::VERSION_NAME;
use tokio::net::UdpSocket;
use tokio_util::sync::CancellationToken;

use limit::Limit;

/// As vanilla reads: a longer datagram is cut.
const MAX_DATAGRAM: usize = 1460;
/// How long a full stat is kept, as in vanilla.
const FULL_CACHE: Duration = Duration::from_secs(5);

/// What the answers are made of.
pub(crate) struct Game {
    ctx: Arc<EdgeContext>,
    address: SocketAddr,
    clock: Arc<dyn Clock>,
}

impl Game {
    pub(crate) fn new(config: &Config, ctx: Arc<EdgeContext>, clock: Arc<dyn Clock>) -> Self {
        Self {
            ctx,
            address: config.bind,
            clock,
        }
    }

    /// The same, with the address that the game listens on.
    pub(crate) fn listening(mut self, address: SocketAddr) -> Self {
        self.address = address;
        self
    }

    fn stat(&self) -> Stat {
        let live = self.ctx.settings.access.live();
        Stat {
            motd: live.motd(),
            version: VERSION_NAME.to_owned(),
            map: self.ctx.default_world_name().unwrap_or_default(),
            online: self.ctx.counted(),
            max: live.max_players(),
            port: self.address.port(),
            ip: self.address.ip().to_string(),
        }
    }
}

struct Answers {
    game: Game,
    tokens: Tokens,
    limit: Limit,
    start: Instant,
    /// The body of the full stat and when it was made.
    full: Option<(Instant, Vec<u8>)>,
}

impl Answers {
    fn answer(&mut self, datagram: &[u8], from: SocketAddr, now: Instant) -> Option<Vec<u8>> {
        let age = now.saturating_duration_since(self.start).as_secs();
        if !self.limit.allow(from.ip(), age) {
            return None;
        }
        let step = age / TOKEN_STEP_SECS;
        match query::parse(datagram)? {
            Request::Handshake { session } => Some(query::handshake_answer(
                session,
                self.tokens.issue(from, step),
            )),
            Request::Stat {
                session,
                token,
                full,
            } => {
                if !self.tokens.accepts(from, step, token) {
                    return None;
                }
                Some(if full {
                    query::stat_answer(session, self.full(now))
                } else {
                    query::stat_answer(session, &query::basic_body(&self.game.stat()))
                })
            }
        }
    }

    fn full(&mut self, now: Instant) -> &[u8] {
        let game = &self.game;
        let fresh = |made: Instant| now.saturating_duration_since(made) < FULL_CACHE;
        if !self.full.as_ref().is_some_and(|(made, _)| fresh(*made)) {
            self.full = None;
        }
        let (_, body) = self.full.get_or_insert_with(|| {
            let body = query::full_body(&game.stat(), &game.ctx.player_names());
            (now, body)
        });
        body
    }
}

/// Answers the datagrams on `socket` until `stop` is cancelled.
pub(crate) async fn serve(socket: UdpSocket, game: Game, stop: CancellationToken) {
    let tokens = match Tokens::new() {
        Ok(tokens) => tokens,
        Err(e) => {
            tracing::error!(exception.message = %e, "Query is off: no randomness");
            return;
        }
    };
    let clock = Arc::clone(&game.clock);
    let mut answers = Answers {
        game,
        tokens,
        limit: Limit::new(),
        start: clock.now(),
        full: None,
    };
    let mut buffer = [0; MAX_DATAGRAM];
    loop {
        let received = tokio::select! {
            r = socket.recv_from(&mut buffer) => r,
            () = stop.cancelled() => return,
        };
        let (length, from) = match received {
            Ok(received) => received,
            Err(e) => {
                tracing::debug!(exception.message = %e, "Query receive failed");
                clock::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let datagram = buffer.get(..length).unwrap_or_default();
        if let Some(answer) = answers.answer(datagram, from, clock.now()) {
            // UDP may lose it anyway: a full send buffer drops it instead of waiting.
            if let Err(e) = socket.try_send_to(&answer, from) {
                tracing::debug!(exception.message = %e, "Query answer not sent");
            }
        }
    }
}
