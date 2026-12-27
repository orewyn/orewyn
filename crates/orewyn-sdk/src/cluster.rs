//! Calls of cluster-scope contracts (`host:cluster/services`): their provider runs once, on
//! the service instance, so every game instance shares its state. Needs the contract in
//! `permissions.cluster-services` and a world-aware plugin world.
//!
//! [`crate::Ctx::cluster_call`] returns a [`Ticket`](crate::Ticket). The answer arrives in a later tick at
//! `#[orewyn::cluster_done]` as an [`Answer`](crate::Answer) with a [`Plain`]. Arguments and the result are [`Plain`] values. A handle means
//! something on one instance only, so name a player by UUID.
//!
//! The host never repeats a call. [`Error::cluster`](crate::Error::cluster) says why a call
//! failed. [`ClusterError::Unavailable`] says that the provider did not
//! run it. After [`ClusterError::Lost`], the provider can have run it, so only repeat a call
//! that does no harm twice.
//!
//! The provider is a plugin like any other, with `roles = ["service"]`, that implements the
//! contract with `#[orewyn::provides]` ([the guide](https://github.com/orewyn/orewyn/blob/main/docs/guides/sdk/contracts.md#cluster-scope)).
//!
//! ```
//! # #[cfg(any(feature = "world-plugin", feature = "stateful-world-plugin"))]
//! # mod example {
//! use orewyn::cluster::{ClusterError, Plain};
//! use orewyn::prelude::*;
//!
//! #[orewyn::plugin]
//! #[derive(Default)]
//! struct Plot;
//!
//! #[orewyn::handlers]
//! impl Plot {
//!     #[orewyn::command("draw <litres:int>")]
//!     fn draw(&mut self, ctx: &mut Ctx, _cmd: &Command, litres: i32) -> Result<(), Error> {
//!         let litres = Plain::U32(litres.try_into().map_err(|_| Error::new("not that much"))?);
//!         ctx.cluster_call("acme:well/api", "draw", &[litres])?;
//!         Ok(())
//!     }
//!
//!     #[orewyn::cluster_done]
//!     fn drawn(&mut self, ctx: &mut Ctx, answer: &Answer<Plain>) {
//!         match &answer.result {
//!             Ok(Plain::U32(left)) => ctx.info(&format!("{left} litres left")),
//!             Err(e) if matches!(e.cluster(), Some(ClusterError::Lost(_))) => ctx.warn("drawn?"),
//!             other => ctx.warn(&format!("no water: {other:?}")),
//!         }
//!     }
//! }
//! # }
//! # fn main() {}
//! ```

pub use orewyn_shared::world::cluster::{ClusterError, Plain};

use crate::answer::Answer;
use crate::error::Error;

/// The sender of the answers to the calls of this copy.
pub(crate) const SENDER: &str = "host:cluster";

pub(crate) fn answer(ticket: u64, bytes: &[u8]) -> Answer<Plain> {
    let result = orewyn_shared::world::cluster::decode_answer(bytes).unwrap_or_else(|| {
        let why = "the answer of the call is not valid";
        Err(ClusterError::Failed(why.into()))
    });
    Answer::new(ticket, result.map_err(Error::from))
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::Plain;
    use crate::answer::Ticket;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::cluster::services;

    impl Ctx {
        /// Calls `function` of the cluster-scope `contract` ([`crate::cluster`]).
        ///
        /// # Errors
        ///
        /// When the manifest does not list the contract, the arguments are over 256 KiB or 16
        /// calls are open. Everything that the link or the provider says arrives with the
        /// answer.
        pub fn cluster_call(
            &mut self,
            contract: &str,
            function: &str,
            args: &[Plain],
        ) -> Result<Ticket, Error> {
            let args = orewyn_shared::world::cluster::encode_args(args);
            Ok(Ticket(services::call(contract, function, &args)?))
        }
    }
}
