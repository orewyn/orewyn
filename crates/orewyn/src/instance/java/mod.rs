//! What takes players: the listener of the game, the edge behind it and the
//! Query answers. A game instance has none of them, and a build without the
//! `java` feature has none of this module ([ADR-0385](../../docs/adr/ADR-0385-game-build.md)).

mod accept;
mod favicon;
mod forwarding;
mod greeting;
mod query;
mod settings;

pub(crate) use forwarding::external;

use crate::clock::{Clock, SystemClock};
use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context as _;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::config::Config;
use crate::edge::{Auth, ChatSigning, EdgeContext, EdgeSettings};
use crate::instance::metrics::Metrics;
use crate::instance::running::{Listening, Parts};
use crate::net::{ConnectionConfig, Listener};

/// What is read before the worlds start, so that a bad file stops the start early.
pub(super) struct Java {
    greeting: greeting::Greeting,
    auth: Auth,
    chat: Option<ChatSigning>,
    clock: Arc<dyn Clock>,
}

impl Java {
    pub(super) fn prepare(config: &Config, metrics: &Metrics) -> anyhow::Result<Self> {
        let clock: Arc<dyn Clock> = Arc::new(SystemClock);
        Ok(Self {
            greeting: greeting::load(config)?,
            auth: settings::auth(config, metrics.instruments(), Arc::clone(&clock))?,
            chat: settings::chat_signing(config, metrics.instruments(), Arc::clone(&clock))?,
            clock,
        })
    }

    /// An edge over `parts.link`. `adjust` changes the settings that the config
    /// does not decide: on a proxy they are those of the game instance.
    pub(super) fn context(
        &self,
        config: &Config,
        parts: Parts<'_>,
        shutdown: &CancellationToken,
        adjust: impl FnOnce(&mut EdgeSettings),
    ) -> anyhow::Result<Arc<EdgeContext>> {
        let mut edge = settings::edge_settings(
            config,
            self.greeting.clone(),
            parts.worlds,
            Some(parts.blocks),
            parts.access,
            (parts.spawns, parts.tags),
            crate::instance::vanilla::edge_ids(&config.data_dir)?,
        );
        edge.chat.clone_from(&self.chat);
        adjust(&mut edge);
        Ok(Arc::new(EdgeContext::new(
            edge,
            self.auth.clone(),
            parts.link,
            crate::instance::running::random_uuid()?,
            parts.registries,
            (shutdown.clone(), Arc::clone(&self.clock)),
        )?))
    }

    /// Builds the edge and starts accepting players.
    pub(super) async fn open(
        self,
        config: &Config,
        parts: Parts<'_>,
        shutdown: &CancellationToken,
        tasks: &TaskTracker,
    ) -> anyhow::Result<Listening> {
        let ctx = self.context(config, parts, shutdown, |_| {})?;
        let game = query::Game::new(config, Arc::clone(&ctx));
        let edge = move || Some(Arc::clone(&ctx));
        let (addr, accept) = listen(config, edge, shutdown, tasks).await?;
        let game = game.listening(addr);
        Ok(Listening {
            addr,
            accept,
            query: Some(Box::new(move |socket, stop| {
                Box::pin(query::serve(socket, game, stop))
            })),
        })
    }
}

/// Listens on the game port. `edge` gives the edge that serves a new connection;
/// without one the connection is closed.
pub(super) async fn listen(
    config: &Config,
    edge: impl Fn() -> Option<Arc<EdgeContext>> + Send + 'static,
    shutdown: &CancellationToken,
    tasks: &TaskTracker,
) -> anyhow::Result<(SocketAddr, JoinHandle<()>)> {
    let limits = settings::limits(config);
    let listener = Listener::bind(config.bind, limits, ConnectionConfig::default())
        .await
        .with_context(|| format!("binding {}", config.bind))?
        .behind(&config.proxy_protocol_trusted);
    let addr = listener.local_addr()?;
    let accept = tokio::spawn(accept::run(listener, edge, shutdown.clone(), tasks.clone()));
    tracing::info!(server.address = %addr.ip(), server.port = addr.port(), "listening");
    Ok((addr, accept))
}
