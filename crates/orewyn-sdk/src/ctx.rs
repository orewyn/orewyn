//! The context of a call: the tick, the scope, the rows of the queries and
//! the command buffer.

use alloc::string::String;
use alloc::vec::Vec;

use crate::components::{Row, Rows, encode_rows};
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::messages::Message;
use crate::random::{Random, hash_name};
use crate::scope::Scope;
use crate::world::orewyn::plugin::types as t;

/// The rows of one query, as the host sent them.
#[derive(Debug, Default, Clone)]
pub struct QueryData {
    pub(crate) name: String,
    pub(crate) rows: usize,
    pub(crate) handles: Vec<u8>,
    pub(crate) columns: Vec<(String, Vec<u8>)>,
}

/// One query's rows for the call: handles and columns.
#[derive(Debug, Clone, Copy)]
pub struct Query<'a> {
    data: &'a QueryData,
}

impl<'a> Query<'a> {
    /// The number of rows.
    #[must_use]
    pub const fn rows(&self) -> usize {
        self.data.rows
    }

    /// The player handle of each row, if the rows are players.
    pub fn players(&self) -> impl Iterator<Item = PlayerHandle> + use<'a> {
        self.data.handles.as_chunks::<8>().0.iter().map(|c| {
            let word = |b: &[u8]| b.try_into().map_or(0, u32::from_le_bytes);
            PlayerHandle::new(word(&c[..4]), word(&c[4..]))
        })
    }

    /// The rows of one component, in entity-ID order.
    #[must_use]
    pub fn column<T: Row>(&self, component: &str) -> Rows<'a, T> {
        let bytes = self
            .data
            .columns
            .iter()
            .find(|(c, _)| c == component)
            .map_or(&[][..], |(_, b)| b.as_slice());
        Rows::new(bytes)
    }
}

/// What a handler knows about the call, and the buffer of what it asks the host to do.
#[derive(Debug)]
pub struct Ctx {
    pub(crate) tick: u64,
    pub(crate) scope: Scope,
    pub(crate) queries: Vec<QueryData>,
    pub(crate) commands: Vec<t::Command>,
    pub(crate) writes: Vec<t::WriteColumn>,
    pub(crate) messages: Vec<Message>,
    pub(crate) event_id: u64,
    pub(crate) event_world: String,
    pub(crate) arrival: Option<core::time::Duration>,
    /// The sections that [`Ctx::block`] copied in this call.
    #[cfg(orewyn_worlds)]
    pub(crate) sections: crate::blocks::sections::Sections,
    /// The large builds that still have blocks to write, oldest first.
    #[cfg(orewyn_worlds)]
    pub(crate) builds: alloc::collections::VecDeque<crate::blocks::build::Job>,
    /// Writes the next part of the oldest build; set by the first build. The runtime calls
    /// through it, so that only a plugin that builds imports the write calls of
    /// `host:blocks`, which the host refuses to link without the permission.
    #[cfg(orewyn_worlds)]
    pub(crate) advance_builds: Option<fn(&mut Self)>,
}

impl Ctx {
    pub(crate) const fn new() -> Self {
        Self {
            tick: 0,
            scope: Scope::Instance,
            queries: Vec::new(),
            commands: Vec::new(),
            writes: Vec::new(),
            messages: Vec::new(),
            event_id: 0,
            event_world: String::new(),
            arrival: None,
            #[cfg(orewyn_worlds)]
            sections: crate::blocks::sections::Sections::new(),
            #[cfg(orewyn_worlds)]
            builds: alloc::collections::VecDeque::new(),
            #[cfg(orewyn_worlds)]
            advance_builds: None,
        }
    }

    /// The tick of this call. A plugin has no clock: this is its time.
    #[must_use]
    pub const fn tick(&self) -> u64 {
        self.tick
    }

    /// The scope of this copy.
    #[must_use]
    pub const fn scope(&self) -> &Scope {
        &self.scope
    }

    /// The ID of the event that the handler is called for, in this tick.
    #[must_use]
    pub const fn event_id(&self) -> u64 {
        self.event_id
    }

    /// The world of the event that the handler is called for, empty when it has none.
    #[must_use]
    pub fn event_world(&self) -> &str {
        &self.event_world
    }

    /// When the client's message behind the event of this call reached the instance,
    /// measured from when the tick before took the client messages. Two events
    /// of one tick differ by their real distance, and events of following ticks by
    /// about 50 ms more. Only client events, those with a `seq`, have one: `None`
    /// for other events, such as a block break or an item drop, for a client event
    /// that no message raised, and for a call that is for no event. A replay gives the recorded values.
    #[must_use]
    pub const fn arrival(&self) -> Option<core::time::Duration> {
        self.arrival
    }

    /// The rows of a query of the manifest.
    #[must_use]
    pub fn query(&self, name: &str) -> Option<Query<'_>> {
        self.queries
            .iter()
            .find(|q| q.name == name)
            .map(|data| Query { data })
    }

    /// Returns new rows for one component of one query: one row for each row
    /// of the query. The manifest must grant the write.
    ///
    /// # Errors
    ///
    /// When the query is unknown or `values` has not one row for each row of the query.
    pub fn write<T: Row>(
        &mut self,
        query: &str,
        component: &str,
        values: &[T],
    ) -> Result<(), Error> {
        let rows = self
            .queries
            .iter()
            .find(|q| q.name == query)
            .map(|q| q.rows)
            .ok_or_else(|| Error::new(alloc::format!("no query `{query}` in this call")))?;
        if rows != values.len() {
            return Err(Error::new(alloc::format!(
                "the query `{query}` has {rows} rows, got {} values",
                values.len()
            )));
        }
        self.writes.push(t::WriteColumn {
            query: query.into(),
            component: component.into(),
            data: encode_rows(values),
        });
        Ok(())
    }

    /// A generator for one entity or chunk `id` in this tick, salted by the
    /// scope of this copy so that copies do not repeat each other.
    #[must_use]
    pub fn random(&self, id: u64) -> Random {
        let salt = hash_name(&self.scope.state_key());
        Random::seeded(salt, id, self.tick)
    }
}
