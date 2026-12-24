//! Serving HTTP. The instance listens and hands your plugin the requests for
//! `/<namespace>/<name>/...`; the plugin opens no socket. Needs the permission
//! `host:http/serve`, a world-aware plugin world, instance scope and
//! `http.enabled` in the instance config.
//!
//! A request arrives at `#[orewyn::http]` in a tick. Answer it with
//! `ctx.respond`, then or in a later tick; after 30 seconds the client gets an
//! error. `Authorization` and `Origin` are yours to check.
//!
//! ```
//! use orewyn::http::{Incoming, Response};
//! use orewyn::prelude::*;
//!
//! fn answer(ctx: &mut Ctx, incoming: &Incoming) {
//!     let response = match incoming.request.path.as_str() {
//!         "/hello" => Response::new(200).body("text/plain", "hello"),
//!         _ => Response::new(404),
//!     };
//!     let _ = ctx.respond(incoming.id, &response);
//! }
//! # let _ = answer;
//! ```

pub use orewyn_shared::world::http::{MAX_REQUEST_BODY, MAX_RESPONSE_BODY, Request, Response};

/// The name of the sender of an HTTP request among the bus messages.
pub(crate) const SENDER: &str = "host:http";

/// The number of a request, to answer it with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RequestId(pub u64);

/// A request that waits for your response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    /// What to answer it with.
    pub id: RequestId,
    /// The request.
    pub request: Request,
}

pub(crate) fn incoming(number: u64, bytes: &[u8]) -> Option<Incoming> {
    Some(Incoming {
        id: RequestId(number),
        request: orewyn_shared::world::db::decode(bytes)?,
    })
}

#[cfg(orewyn_worlds)]
mod calls {
    use orewyn_shared::world::db::encode;

    use super::{RequestId, Response};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::http::serve;

    impl Ctx {
        /// Answers an HTTP request. A request that was answered, or whose
        /// client gave up, is ignored.
        ///
        /// # Errors
        ///
        /// A status outside 200 to 599, a body over 8 MiB, a bad header, a
        /// decide handler or a missing permission.
        pub fn respond(&mut self, request: RequestId, response: &Response) -> Result<(), Error> {
            Ok(serve::respond(request.0, &encode(response))?)
        }
    }
}
