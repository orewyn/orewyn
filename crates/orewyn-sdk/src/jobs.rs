//! Long calculations beside the tick (`host:jobs/run`). Needs the permission `host:jobs/run`
//! and a world-aware plugin world.
//!
//! A call of a plugin holds the tick and traps after some milliseconds. A job runs on a thread
//! of its own instead. [`crate::Ctx::start_job`] takes its input and returns a [`Ticket`](crate::Ticket),
//! the `#[orewyn::job]` method computes the result, and the result arrives in a later tick at
//! `#[orewyn::job_done]`.
//!
//! The job runs in a fresh copy of the plugin. The fields hold their defaults, and `start`
//! has not run. Every host call except the log and the telemetry traps. The instance writes
//! the lines of `ctx.info` and the other log methods. All that the job needs is in its input. A job that runs longer than `plugin-limits.job-deadline-ms` is
//! stopped, and the result is an error.
//!
//! ```
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! # mod example {
//! use orewyn::prelude::*;
//!
//! #[orewyn::plugin]
//! #[derive(Default)]
//! struct Primes;
//!
//! #[orewyn::handlers]
//! impl Primes {
//!     #[orewyn::command("primes <below:int>")]
//!     fn primes(&mut self, ctx: &mut Ctx, _cmd: &Command, below: i32) -> Result<(), Error> {
//!         ctx.start_job(&below.to_le_bytes())?;
//!         Ok(())
//!     }
//!
//!     #[orewyn::job]
//!     fn count(&mut self, _ctx: &mut Ctx, input: &[u8]) -> Result<Vec<u8>, Error> {
//!         let below = input.try_into().map(i32::from_le_bytes);
//!         let below = below.map_err(|_| Error::new("the input is not a number"))?;
//!         let primes = (2..below).filter(|n| (2..*n).all(|d| n % d != 0)).count();
//!         Ok(primes.to_string().into_bytes())
//!     }
//!
//!     #[orewyn::job_done]
//!     fn done(&mut self, ctx: &mut Ctx, done: &Answer<Vec<u8>>) {
//!         if let Ok(result) = &done.result {
//!             ctx.info(String::from_utf8_lossy(result));
//!         }
//!     }
//! }
//! # }
//! # fn main() {}
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::images::{decode_rendered, encode_rendered};

use crate::answer::Answer;
use crate::error::Error;

/// The sender of the results of the jobs of this copy.
pub(crate) const SENDER: &str = "host:jobs";
/// The sender of the one message that a job copy gets.
pub(crate) const INPUT_SENDER: &str = "host:jobs/run";
/// The event that a job copy raises with its result.
pub(crate) const DONE_EVENT: &str = "host:jobs/done";

// The result of a job travels in the same form as a rendered picture: a tag byte, then the
// bytes or the error text.
pub(crate) fn done(ticket: u64, bytes: &[u8]) -> Answer<Vec<u8>> {
    let result = match decode_rendered(bytes) {
        Some(answer) => answer.map_err(Error::from),
        None => Err(Error::new("the result of the job is not valid")),
    };
    Answer::new(ticket, result)
}

pub(crate) fn encoded(result: Result<Vec<u8>, Error>) -> Vec<u8> {
    encode_rendered(&result.map_err(|e| String::from(e.message())))
}

#[cfg(orewyn_worlds)]
mod calls {
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::jobs::run;

    impl Ctx {
        /// Starts a job of this plugin with `input` ([`crate::jobs`]).
        ///
        /// # Errors
        ///
        /// When the input is over 1 MiB, 4 jobs are open, the pool is busy or the permission
        /// is missing.
        pub fn start_job(&mut self, input: &[u8]) -> Result<Ticket, Error> {
            Ok(Ticket(run::start(input)?))
        }
    }
}
