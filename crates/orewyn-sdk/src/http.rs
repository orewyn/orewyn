//! Serving and sending HTTP. To serve, the instance listens and hands your plugin the requests for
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
//!
//! To send, the plugin needs the permission `host:http/send`, and the admin lists
//! the host in the config. `ctx.send_http` does not wait: the answer arrives in a later
//! tick at `#[orewyn::http_reply]`.
//!
//! ```
//! use orewyn::http::{Outgoing, Reply};
//! use orewyn::prelude::*;
//!
//! fn vote(ctx: &mut Ctx) {
//!     let _ = ctx.send_http(&Outgoing::post("https://example.com/vote", "text/plain", "Ann"));
//! }
//! fn answered(ctx: &mut Ctx, reply: &Reply) {
//!     match &reply.result {
//!         Ok(response) => ctx.info(&format!("{}", response.status)),
//!         Err(why) => ctx.info(why),
//!     }
//! }
//! # let _ = (vote, answered);
//! ```

pub use orewyn_shared::world::fetch::{MAX_ANSWER_BODY, MAX_SENT_BODY, Outgoing};
pub use orewyn_shared::world::http::{MAX_REQUEST_BODY, MAX_RESPONSE_BODY, Request, Response};

/// The name of the sender of an answer to a sent request among the host messages.
pub(crate) const REPLY_SENDER: &str = "host:http/send";

/// The number of a sent request, to match it with its answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ticket(pub u64);

/// The answer of a request that this copy sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// The ticket that the send returned.
    pub ticket: Ticket,
    /// The response of the server, or why there is none.
    pub result: Result<Response, alloc::string::String>,
}

pub(crate) fn reply(ticket: u64, bytes: &[u8]) -> Reply {
    Reply {
        ticket: Ticket(ticket),
        result: orewyn_shared::world::fetch::decode(bytes)
            .unwrap_or_else(|| Err("the answer of the request is not valid".into())),
    }
}

/// The name of the sender of an HTTP request among the host messages.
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

    use super::{Outgoing, RequestId, Response, Ticket};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::http::{send, serve};

    impl Ctx {
        /// Sends a request to a host that the config lists for this plugin. It
        /// does not wait: the answer, or why the request was not sent, arrives
        /// at `#[orewyn::http_reply]`.
        ///
        /// # Errors
        ///
        /// A body over 1 MiB, 8 requests open, a decide handler or a missing
        /// permission.
        pub fn send_http(&mut self, request: &Outgoing) -> Result<Ticket, Error> {
            Ok(Ticket(send::send(&encode(request))?))
        }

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
