//! The database as plugins reach it: a queue for each plugin, and the reply
//! back to the copy that asked.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::config::NamespaceFile;
use crate::model::{EdgeLink, HostReply};
use crate::plugin::Manifest;
use orewyn_shared::world::db::{Reply, Request, decode, encode};
use tokio::runtime::Handle;

use super::{Database, Namespace, Queue};

/// What the plugins of an instance reach the database through. The default has
/// no database: a request gets its number and nothing runs, which is what a
/// replay needs, because the recording holds the replies.
#[derive(Default)]
pub struct PluginDb {
    live: Option<Live>,
}

struct Live {
    database: Arc<Database>,
    link: EdgeLink,
    runtime: Handle,
    /// The `database` tables of the config, by plugin ID.
    configured: BTreeMap<String, NamespaceFile>,
    /// A plugin keeps its queue over a reload, so its requests stay in order.
    queues: Mutex<BTreeMap<(String, Namespace), Arc<Queue>>>,
}

impl PluginDb {
    /// Plugins reach `database`; replies go to the kernel through `link`.
    #[must_use]
    pub fn new(
        database: Arc<Database>,
        link: EdgeLink,
        runtime: Handle,
        configured: BTreeMap<String, NamespaceFile>,
    ) -> Self {
        Self {
            live: Some(Live {
                database,
                link,
                runtime,
                configured,
                queues: Mutex::default(),
            }),
        }
    }

    /// The database that the plugins reach; `None` when there is none.
    #[must_use]
    pub fn database(&self) -> Option<Arc<Database>> {
        self.live.as_ref().map(|l| Arc::clone(&l.database))
    }

    /// The queue of the plugin of `manifest`; `None` when there is no database.
    ///
    /// # Errors
    ///
    /// A namespace that the config or the manifest does not allow.
    pub fn queue(&self, manifest: &Manifest) -> Result<Option<Arc<Queue>>, String> {
        let Some(live) = &self.live else {
            return Ok(None);
        };
        let id = manifest.id.to_string();
        let namespace = namespace(&id, manifest, live.configured.get(&id))?;
        let mut queues = live.queues.lock().unwrap_or_else(PoisonError::into_inner);
        let queue = queues
            .entry((id.clone(), namespace.clone()))
            .or_insert_with(|| Arc::new(live.database.queue(id, namespace)));
        Ok(Some(Arc::clone(queue)))
    }

    /// Sends the request of one copy of `plugin`; its reply carries `ticket`.
    /// `awaited` is dropped once the reply is queued, so that its owner can wait for it.
    ///
    /// # Errors
    ///
    /// A request that does not read, or too many that wait already.
    pub fn submit(
        &self,
        queue: Option<&Queue>,
        plugin: &str,
        ticket: u64,
        awaited: impl Send + 'static,
        bytes: &[u8],
    ) -> Result<(), String> {
        let request: Request = decode(bytes).ok_or("the database request is not valid")?;
        let (Some(queue), Some(live)) = (queue, &self.live) else {
            return Ok(());
        };
        let mut reply = HostReply {
            plugin: plugin.to_owned(),
            ticket,
            bytes: Vec::new(),
        };
        let (link, runtime) = (live.link.clone(), live.runtime.clone());
        queue.submit(request, move |answer: Reply| {
            reply.bytes = encode(&answer);
            deliver(link, &runtime, Box::new(reply));
            // Not before the answer is queued. A full queue lets the ticks go on, which
            // are what empties it.
            drop(awaited);
        })
    }
}

/// Hands a reply to the kernel, waiting while its queue is full.
fn deliver(link: EdgeLink, runtime: &Handle, reply: Box<HostReply>) {
    let Err(mut reply) = link.database(reply) else {
        return;
    };
    runtime.spawn(async move {
        loop {
            orewyn_model::clock::sleep(Duration::from_millis(5)).await;
            match link.database(reply) {
                Ok(()) => return,
                Err(again) => reply = again,
            }
        }
    });
}

/// The config wins over the manifest; a plugin that asks for nothing gets its
/// ID as the prefix. A schema is another database, and on `SQLite` another
/// file, which the approval of `host:database/use` does not show: only the
/// config sets one.
fn namespace(
    id: &str,
    manifest: &Manifest,
    configured: Option<&NamespaceFile>,
) -> Result<Namespace, String> {
    let requested = &manifest.database;
    let none = String::new();
    let (prefix, suffix, schema) = match configured {
        Some(c) => (&c.prefix, &c.suffix, &c.schema),
        None if requested.schema.is_empty() => (&requested.prefix, &requested.suffix, &none),
        None => {
            return Err(format!(
                "only the config of the instance sets a schema: to allow this one, \
                 add schema = {:?} to [plugins.\"{id}\".database]",
                requested.schema
            ));
        }
    };
    let mut prefix = prefix.clone();
    if prefix.is_empty() && suffix.is_empty() && schema.is_empty() {
        prefix = id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .chain(['_'])
            .collect();
    }
    let schema = (!schema.is_empty()).then_some(schema.as_str());
    Namespace::new(&prefix, suffix, schema).map_err(|e| e.to_string())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "tests")]
mod tests {
    use super::*;

    #[test]
    fn a_schema_comes_from_the_config_only() {
        let manifest = Manifest::parse(
            "id = \"t:shop\"\nversion = \"1.0.0\"\n\
             [permissions]\nrequest = [\"host:database/use\"]\n\
             [database]\nschema = \"economy\"\n",
        )
        .unwrap();
        let refused = namespace("t:shop", &manifest, None).unwrap_err();
        assert!(refused.contains("schema = \"economy\""), "{refused}");

        let file = NamespaceFile {
            schema: "economy".to_owned(),
            ..NamespaceFile::default()
        };
        let allowed = namespace("t:shop", &manifest, Some(&file)).unwrap();
        assert_eq!(allowed.schema(), Some("economy"));
    }
}
