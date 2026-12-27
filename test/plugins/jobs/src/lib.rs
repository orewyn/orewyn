//! `crunch <what>` starts a job from the console and logs how it ends, and how many ticks
//! later.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::vec::Vec;

use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Jobs {
    /// The open jobs, what they do and the tick they started in.
    open: Vec<(Ticket, alloc::string::String, u64)>,
}

#[orewyn::handlers]
impl Jobs {
    #[orewyn::command("crunch <what:word>")]
    fn crunch(&mut self, ctx: &mut Ctx, _cmd: &Command, what: &str) -> Result<(), Error> {
        match ctx.start_job(what.as_bytes()) {
            Ok(ticket) => self.open.push((ticket, what.into(), ctx.tick())),
            Err(e) => ctx.info(&format!("job {what} refused: {}", e.message())),
        }
        Ok(())
    }

    #[orewyn::job]
    fn work(&mut self, ctx: &mut Ctx, input: &[u8]) -> Result<Vec<u8>, Error> {
        match input {
            // Some hundred times the deadline of a call.
            b"long" => Ok(format!("{}", burn(300_000_000)).into_bytes()),
            b"forever" => loop {
                burn(1_000_000);
            },
            b"log" => {
                ctx.info("a line from a job");
                Ok(b"logged".to_vec())
            }
            b"world" => {
                ctx.world("orewyn:world")?;
                Ok(b"saw the world".to_vec())
            }
            b"memory" => {
                let mut big = Vec::new();
                big.resize(128 << 20, 1u8);
                Ok(format!("{}", core::hint::black_box(&big).len()).into_bytes())
            }
            // The copy is fresh: the open jobs of the caller are not here.
            b"fresh" => Ok(format!("{} open", self.open.len()).into_bytes()),
            _ => Err(Error::new("no such work")),
        }
    }

    #[orewyn::job_done]
    fn done(&mut self, ctx: &mut Ctx, done: &Answer<Vec<u8>>) {
        let Some(at) = self.open.iter().position(|(t, ..)| *t == done.ticket) else {
            return;
        };
        let (_, what, started) = self.open.remove(at);
        let ticks = ctx.tick() - started;
        match &done.result {
            Ok(result) => {
                let result = alloc::string::String::from_utf8_lossy(result);
                ctx.info(&format!("job {what} gave {result} after {ticks} ticks"));
            }
            Err(e) => ctx.info(&format!("job {what} failed: {}", e.message())),
        }
    }
}

fn burn(rounds: u64) -> u64 {
    (0..rounds).fold(0, |sum, n| core::hint::black_box(sum ^ n.wrapping_mul(31)))
}
