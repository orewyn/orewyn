//! The database as the host sees it: one queue for each plugin.

use crate::plugin::logs::{self, Quote};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use orewyn_shared::world::db::{Output, Reply, Request};
use tokio::runtime::Handle;
use tokio::sync::{OnceCell, mpsc};

use crate::kernel::replay::clock;
use crate::plugin::host::db::backend::{Pool, unverified_host};
use crate::plugin::host::db::error::Error;
use crate::plugin::host::db::migrate::migrate;
use crate::plugin::host::db::namespace::Namespace;
use crate::plugin::host::db::url::Kind;
use crate::telemetry::Instruments;
use crate::telemetry::spans;
use tracing::Instrument as _;
use tracing::field::Empty;

/// What bounds the database use of an instance.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Connections for each schema.
    pub connections: u32,
    /// The longest one batch may take. Migrations may take ten times as long.
    pub timeout: Duration,
    /// The most rows in one reply.
    pub rows: usize,
    /// The most bytes of values in one reply.
    pub bytes: usize,
    /// The most requests of one plugin that can wait.
    pub waiting: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 8,
            timeout: Duration::from_secs(10),
            rows: 10_000,
            bytes: 4 * 1024 * 1024,
            waiting: 256,
        }
    }
}

/// One database and its pools, one for each schema in use.
pub struct Database {
    url: String,
    kind: Kind,
    limits: Limits,
    runtime: Handle,
    instruments: Instruments,
    pools: Mutex<BTreeMap<Option<String>, Arc<OnceCell<Pool>>>>,
    /// The schemas of the plugins that have a queue, connected or not.
    schemas: Mutex<BTreeSet<String>>,
}

type Done = Box<dyn FnOnce(Reply) + Send>;

/// The way in for one plugin. Its requests run one after another, so a query
/// sent after [`Request::Migrate`] sees the migrated tables.
pub struct Queue {
    jobs: mpsc::Sender<(Request, Done)>,
}

impl Queue {
    /// Adds a request. `done` gets the reply, on a task of the runtime.
    ///
    /// # Errors
    ///
    /// When too many requests of the plugin wait already.
    pub fn submit(
        &self,
        request: Request,
        done: impl FnOnce(Reply) + Send + 'static,
    ) -> Result<(), String> {
        self.jobs
            .try_send((request, Box::new(done)))
            .map_err(|_| "too many database requests are waiting".to_owned())
    }
}

impl std::fmt::Debug for Database {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Not the URL, which can hold a password.
        f.debug_struct("Database")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl Database {
    /// A database that connects when the first request needs it.
    ///
    /// # Errors
    ///
    /// A URL of no supported database.
    pub fn new(url: String, limits: Limits, runtime: Handle) -> Result<Arc<Self>, Error> {
        Self::measured(url, limits, runtime, Instruments::default())
    }

    /// Like [`Database::new`], and records each request with `instruments`.
    ///
    /// # Errors
    ///
    /// As `new`.
    pub fn measured(
        url: String,
        limits: Limits,
        runtime: Handle,
        instruments: Instruments,
    ) -> Result<Arc<Self>, Error> {
        let kind = Kind::of(&url)?;
        if let Some(host) = unverified_host(&url, kind) {
            tracing::warn!(
                db.system.name = kind.system(),
                server.address = %host,
                "the database connection does not verify the server"
            );
        }
        Ok(Arc::new(Self {
            url,
            kind,
            limits,
            runtime,
            instruments,
            pools: Mutex::default(),
            schemas: Mutex::default(),
        }))
    }

    /// The queue of `plugin`, whose tables are in `namespace`. Its history of
    /// migrations is kept under the plugin's ID.
    #[must_use]
    pub fn queue(self: &Arc<Self>, plugin: String, namespace: Namespace) -> Queue {
        if let Some(schema) = namespace.schema() {
            let mut schemas = self.schemas.lock().unwrap_or_else(PoisonError::into_inner);
            schemas.insert(schema.to_owned());
        }
        let (jobs, mut inbox) = mpsc::channel::<(Request, Done)>(self.limits.waiting);
        let db = Arc::clone(self);
        // The task ends when the queue is dropped and its jobs are done.
        self.runtime.spawn(async move {
            // ponytail: one batch at a time for each plugin; run batches side
            // by side between migrations if a plugin needs the throughput.
            let mut broken: Option<String> = None;
            while let Some((request, done)) = inbox.recv().await {
                let migration = matches!(request, Request::Migrate(_));
                let reply = match &broken {
                    Some(why) => Err(why.clone()),
                    None => db.answer(&plugin, &namespace, request).await,
                };
                if let Err(why) = &reply {
                    if let Some(why) = logs::quote(&plugin, Quote::Fault, why) {
                        tracing::warn!(
                            plugin.id = %plugin,
                            exception.message = %why,
                            "database request failed"
                        );
                    }
                    if migration {
                        broken = Some(why.clone());
                    }
                }
                done(reply);
            }
        });
        Queue { jobs }
    }

    /// The schemas of the plugins that have a queue.
    #[must_use]
    pub fn schemas(&self) -> BTreeSet<String> {
        let schemas = self.schemas.lock().unwrap_or_else(PoisonError::into_inner);
        schemas.clone()
    }

    fn migration_time(&self) -> Duration {
        self.limits.timeout * 10
    }

    async fn answer(&self, plugin: &str, ns: &Namespace, request: Request) -> Reply {
        let (operation, time) = match &request {
            Request::Batch(_) => ("batch", self.limits.timeout),
            Request::Migrate(_) => ("migrate", self.migration_time()),
        };
        let started = clock::now();
        let system = self.kind.system();
        let span = tracing::info_span!(
            parent: None,
            "db.client.request",
            otel.name = operation,
            otel.kind = "client",
            db.system.name = system,
            db.operation.name = operation,
            plugin.id = plugin,
            error.type = Empty,
            otel.status_code = Empty,
        );
        let answer = tokio::time::timeout(time, self.run(plugin, ns, request))
            .instrument(span.clone())
            .await;
        let error = match &answer {
            Ok(Ok(_)) => None,
            Ok(Err(e)) => Some(e.class()),
            Err(_) => Some("timeout"),
        };
        self.instruments
            .db(started.elapsed(), system, operation, error);
        spans::failed(&span, error);
        answer
            .map_err(|_| format!("the database did not answer in {time:?}"))?
            .map_err(|e| e.to_string())
    }

    async fn run(
        &self,
        plugin: &str,
        ns: &Namespace,
        request: Request,
    ) -> Result<Vec<Output>, Error> {
        let cell = {
            let mut pools = self.pools.lock().unwrap_or_else(PoisonError::into_inner);
            let key = ns.schema().map(str::to_owned);
            Arc::clone(pools.entry(key).or_default())
        };
        let pool = cell
            .get_or_try_init(|| Pool::open(&self.url, self.kind, ns.schema(), &self.limits))
            .await?;
        let done = match request {
            Request::Batch(statements) => pool.batch(ns, statements, &self.limits).await,
            Request::Migrate(migrations) => {
                let time = self.migration_time();
                let affected = migrate(pool, ns, plugin, &migrations, time).await;
                affected.map(|affected| {
                    vec![Output {
                        affected,
                        ..Output::default()
                    }]
                })
            }
        };
        done.map_err(|error| pool.explain(error))
    }
}
