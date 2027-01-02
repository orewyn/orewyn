//! The work that runs beside the tick for a plugin: how much of each kind one plugin has
//! open, and the ticket that its answer carries.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};

use super::{Sender, Worlds, lock_err};

/// A kind of work that answers in a later tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Job {
    /// A search of `host:structures`, or for the nearest biome or point of `host:blocks`.
    Search,
    /// A picture of `host:images`.
    Render,
    /// A lookup of `host:profiles`.
    Profile,
    /// A job of `host:jobs`.
    Compute,
    /// A request of `host:http/send`.
    Fetch,
    /// A call of `host:cluster`.
    Cluster,
    /// A call of `host:nbt` on the saved data of a player.
    PlayerData,
}

impl Job {
    /// The most of this kind that one plugin has open.
    #[must_use]
    pub const fn limit(self) -> u32 {
        match self {
            Self::Search | Self::Compute => 4,
            Self::Render => 2,
            Self::Profile | Self::Fetch => 8,
            Self::Cluster => 16,
            Self::PlayerData => 64,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Search => "searches",
            Self::Render => "renders",
            Self::Profile => "profile lookups",
            Self::Compute => "jobs",
            Self::Fetch => "HTTP requests",
            Self::Cluster => "cluster calls",
            Self::PlayerData => "saved player calls",
        }
    }
}

/// Held by a database request until its answer is in the kernel's queue.
#[derive(Debug)]
pub struct Awaited(Arc<AtomicUsize>);

impl Drop for Awaited {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Worlds {
    /// Counts an answer of the database as on its way, until the result is dropped.
    #[must_use]
    pub fn await_answer(&self) -> Awaited {
        let q = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        q.awaited.fetch_add(1, Ordering::SeqCst);
        Awaited(Arc::clone(&q.awaited))
    }

    /// Whether an answer of the database is on its way.
    pub(crate) fn awaits_answers(&self) -> bool {
        let q = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        q.awaited.load(Ordering::SeqCst) > 0
    }

    /// Counts one more job of a plugin and gives its ticket.
    ///
    /// # Errors
    ///
    /// When the plugin has as many open as [`Job::limit`] allows.
    pub fn open_job(&self, by: &Sender<'_>, job: Job) -> Result<u64, String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let open = q.jobs.entry((by.plugin.to_owned(), job)).or_default();
        if *open >= job.limit() {
            return Err(format!(
                "a plugin has at most {} {} open",
                job.limit(),
                job.name()
            ));
        }
        *open += 1;
        Ok(Self::ticket_locked(&mut q, by))
    }

    /// The answer of one job of `plugin` arrived, or the job never started.
    pub fn end_job(&self, plugin: &str, job: Job) {
        if let Ok(mut q) = self.queue.lock()
            && let Some(open) = q.jobs.get_mut(&(plugin.to_owned(), job))
        {
            *open = open.saturating_sub(1);
        }
    }
}
