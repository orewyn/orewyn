//! Echoes a request: at once, or with the next request for `/later`.
#![no_std]

use orewyn::http::{Incoming, RequestId, Response};
use orewyn::prelude::*;

/// Answers every request with its method, path, query, a header and its body.
#[orewyn::plugin(id = "test:http")]
#[derive(Default)]
struct Echo {
    later: Vec<(RequestId, Response)>,
}

#[orewyn::handlers(id = "test:http")]
impl Echo {
    #[orewyn::http]
    fn request(&mut self, ctx: &mut Ctx, incoming: &Incoming) {
        let r = &incoming.request;
        let head = format!(
            "{} {} {} {}\n",
            r.method,
            r.path,
            r.query,
            r.header("X-Ask").unwrap_or("-")
        );
        let mut body = head.into_bytes();
        body.extend_from_slice(&r.body);
        let response = Response::new(201)
            .header("x-answer", "yes")
            .body("application/octet-stream", body);
        if r.path == "/later" {
            self.later.push((incoming.id, response));
            ctx.warn("holds a request");
            return;
        }
        let _ = ctx.respond(incoming.id, &response);
        for (id, held) in core::mem::take(&mut self.later) {
            let _ = ctx.respond(id, &held);
        }
    }
}
