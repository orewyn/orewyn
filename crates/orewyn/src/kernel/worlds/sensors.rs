//! The queries of `host:sensors` between the plugin that asks and the kernel that looks
//! ([ADR i0637](../../../../../docs/adr/i0637-sensors-answer-many-mobs-in-one-call.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::db;
use orewyn_shared::world::sensors::{BUSY, MAX_SENSE_QUERIES, MAX_SENSE_RANGE, SenseQuery};

use super::{Sender, Worlds, lock_err};
use crate::plugin::contracts::Handle;

/// The largest list of queries of one call, in bytes.
const MAX_BYTES: usize = 1 << 18;

/// The queries of one call.
#[derive(Debug)]
pub(crate) struct SenseBatch {
    pub plugin: String,
    /// The world of the copy that asked; empty at instance scope.
    pub from: String,
    pub region: u64,
    /// The world of the mobs.
    pub world: String,
    pub ticket: u64,
    pub queries: Vec<SenseQuery>,
}

#[derive(Debug, Default)]
pub(super) struct SenseBooks {
    batches: Vec<SenseBatch>,
    /// How many mobs of each plugin this tick asked about.
    asked: BTreeMap<String, usize>,
}

fn checked(bytes: &[u8]) -> Result<Vec<SenseQuery>, String> {
    if bytes.len() > MAX_BYTES {
        return Err(format!(
            "the queries of one call are at most {MAX_BYTES} bytes"
        ));
    }
    let queries: Vec<SenseQuery> = db::decode(bytes).ok_or("the queries are not valid")?;
    if queries.is_empty() {
        return Err("a call asks about at least one mob".to_owned());
    }
    let sees = |q: &SenseQuery| (0.0..=MAX_SENSE_RANGE).contains(&q.follow_range);
    if !queries.iter().all(sees) {
        return Err(format!("a follow range is 0 to {MAX_SENSE_RANGE}"));
    }
    Ok(queries)
}

impl Worlds {
    /// Takes the queries of one call: all of them or none.
    ///
    /// # Errors
    ///
    /// A query that no mob has, or more mobs of the plugin in one tick than
    /// [`MAX_SENSE_QUERIES`], which says [`BUSY`].
    pub(crate) fn ask_senses(
        &self,
        by: &Sender<'_>,
        world: Handle,
        bytes: &[u8],
    ) -> Result<u64, String> {
        let world = self.known(world)?;
        let queries = checked(bytes)?;
        let mut books = self.senses.lock().map_err(|_| lock_err())?;
        let asked = books.asked.get(by.plugin).copied().unwrap_or_default();
        if asked + queries.len() > MAX_SENSE_QUERIES {
            return Err(format!(
                "{BUSY}: the plugin asked about {asked} mobs in this tick, and may about {MAX_SENSE_QUERIES}"
            ));
        }
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let ticket = Self::ticket_locked(&mut q, by);
        drop(q);
        *books.asked.entry(by.plugin.to_owned()).or_default() += queries.len();
        books.batches.push(SenseBatch {
            plugin: by.plugin.to_owned(),
            from: by.world.unwrap_or_default().to_owned(),
            region: by.region,
            world,
            ticket,
            queries,
        });
        Ok(ticket)
    }

    /// The batches of this tick in the order of their senders, so that it does not
    /// depend on which thread ran first.
    pub(crate) fn take_sense_work(&self) -> Vec<SenseBatch> {
        let Ok(mut books) = self.senses.lock() else {
            return Vec::new();
        };
        books.asked.clear();
        let mut batches = std::mem::take(&mut books.batches);
        batches.sort_by(|a, b| {
            (&a.plugin, &a.from, a.region, a.ticket).cmp(&(&b.plugin, &b.from, b.region, b.ticket))
        });
        batches
    }
}
