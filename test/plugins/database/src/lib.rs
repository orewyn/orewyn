//! Counts visits in the shared database and tells each player their number.
#![no_std]

use orewyn::db::{Migration, Output, Statement, Value};
use orewyn::prelude::*;

/// Tells every player who joins how many have joined, over all instances.
#[orewyn::plugin(id = "test:database")]
#[derive(Default)]
struct Visits {
    waiting: Vec<(Ticket, PlayerHandle)>,
}

#[orewyn::handlers(id = "test:database")]
impl Visits {
    #[orewyn::start]
    fn start(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        ctx.migrate(&[
            Migration::new(1, "visits", "CREATE TABLE {{visits}} (n BIGINT NOT NULL)"),
            Migration::new(2, "index", "CREATE INDEX {{visits_n}} ON {{visits}} (n)"),
        ])?;
        Ok(())
    }

    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !event.other_world.is_empty() {
            return;
        }
        let sent = ctx.transaction(vec![
            Statement::new("INSERT INTO {{visits}} (n) VALUES (?)", &[Value::Int(1)]).expect(1),
            count(),
        ]);
        if let Ok(ticket) = sent {
            self.waiting.push((ticket, event.player));
        }
    }

    /// Tells the sender the count again. A scenario cannot see the answer to
    /// a join, which comes before its first step.
    #[orewyn::command("visits", needs_player)]
    fn visits(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let ticket = ctx.transaction(vec![count()])?;
        self.waiting.push((ticket, cmd.player()?));
        Ok(())
    }

    #[orewyn::database]
    fn answered(&mut self, ctx: &mut Ctx, reply: &Answer<Vec<Output>>) {
        let Some(at) = self.waiting.iter().position(|(t, _)| *t == reply.ticket) else {
            return;
        };
        let (_, player) = self.waiting.swap_remove(at);
        let text = match &reply.result {
            Ok(outputs) => match outputs.last().and_then(|o| o.rows.first()?.first()) {
                Some(Value::Int(n)) => format!("visit {n}"),
                other => format!("no count: {other:?}"),
            },
            Err(e) => format!("failed: {e}"),
        };
        let _ = ctx.tell(player, &text);
    }

    /// A query that takes many ticks, for the test of a slow answer.
    #[orewyn::command("count-far", needs_player)]
    fn count_far(&mut self, ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
        let far = "WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM c \
                   WHERE n < 3000000) SELECT COUNT(*) FROM c";
        let ticket = ctx.transaction(vec![Statement::new(far, &[])])?;
        self.waiting.push((ticket, cmd.player()?));
        Ok(())
    }
}

fn count() -> Statement {
    Statement::new("SELECT COUNT(*) FROM {{visits}}", &[])
}
