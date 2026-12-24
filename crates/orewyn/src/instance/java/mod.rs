//! What takes players: the listener of the game, the edge behind it and the
//! Query answers. A game instance has none of them, and a build without the
//! `java` feature has none of this module ([ADR i0550](../../docs/adr/i0550-game-build.md)).

mod accept;
mod favicon;
mod forwarding;
mod greeting;
mod query;
mod settings;

use std::sync::Arc;

use anyhow::Context as _;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::config::Config;
use crate::edge::{Auth, EdgeContext};
use crate::instance::running::{Listening, Parts};
use crate::net::{ConnectionConfig, Listener};

/// What is read before the worlds start, so that a bad file stops the start early.
pub(super) struct Java {
    greeting: greeting::Greeting,
    auth: Auth,
}

impl Java {
    pub(super) fn prepare(config: &Config) -> anyhow::Result<Self> {
        Ok(Self {
            greeting: greeting::load(config)?,
            auth: settings::auth(config)?,
        })
    }

    /// Builds the edge and starts accepting players.
    pub(super) async fn open(
        self,
        config: &Config,
        parts: Parts<'_>,
        shutdown: &CancellationToken,
        tasks: &TaskTracker,
    ) -> anyhow::Result<Listening> {
        let edge = settings::edge_settings(
            config,
            self.greeting,
            parts.worlds,
            Some(parts.blocks),
            parts.access,
            parts.spawns,
            crate::instance::vanilla::player_type(&config.data_dir)?,
        );
        let ctx = Arc::new(EdgeContext::new(
            edge,
            self.auth,
            parts.link,
            crate::instance::running::random_uuid()?,
            parts.registries,
            shutdown.clone(),
        )?);
        let game = query::Game::new(config, Arc::clone(&ctx));
        let limits = settings::limits(config);
        let listener = Listener::bind(config.bind, limits, ConnectionConfig::default())
            .await
            .with_context(|| format!("binding {}", config.bind))?;
        let addr = listener.local_addr()?;
        let accept = tokio::spawn(accept::run(listener, ctx, tasks.clone()));
        tracing::info!(%addr, "listening");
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
