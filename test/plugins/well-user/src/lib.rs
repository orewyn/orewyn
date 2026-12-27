//! `draw <litres>` and `ask <function>` call `test:well/api` on the service instance and
//! log the answer.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::cluster::Plain;
use orewyn::prelude::*;

const WELL: &str = "test:well/api";

#[orewyn::plugin]
#[derive(Default)]
struct User {
    /// The open calls, and what each one asked.
    open: Vec<(Ticket, String)>,
}

impl User {
    fn call(&mut self, ctx: &mut Ctx, what: String, function: &str, args: &[Plain]) {
        match ctx.cluster_call(WELL, function, args) {
            Ok(ticket) => self.open.push((ticket, what)),
            Err(e) => ctx.info(&format!("well {what} not called: {}", e.message())),
        }
    }
}

#[orewyn::handlers]
impl User {
    #[orewyn::command("draw <litres:word>")]
    fn draw(&mut self, ctx: &mut Ctx, _cmd: &Command, litres: &str) -> Result<(), Error> {
        // No error reply: that would need `host:display/write`.
        let number = litres.parse().unwrap_or(u32::MAX);
        self.call(ctx, format!("draw {litres}"), "draw", &[Plain::U32(number)]);
        Ok(())
    }

    #[orewyn::command("ask <function:word>")]
    fn ask(&mut self, ctx: &mut Ctx, _cmd: &Command, function: &str) -> Result<(), Error> {
        let args = [Plain::Str(String::from("Ann"))];
        self.call(ctx, format!("ask {function}"), function, &args);
        Ok(())
    }

    #[orewyn::cluster_done]
    fn done(&mut self, ctx: &mut Ctx, answer: &Answer<Plain>) {
        let Some(at) = self.open.iter().position(|(t, _)| *t == answer.ticket) else {
            return;
        };
        let (_, what) = self.open.remove(at);
        // The reason of a failed call, which the test tells apart.
        let said = match &answer.result {
            Ok(value) => format!("Ok({value:?})"),
            Err(e) => e
                .cluster()
                .map_or_else(|| e.message().into(), |why| format!("Err({why:?})")),
        };
        ctx.info(&format!("well {what} answered {said}"));
    }
}
