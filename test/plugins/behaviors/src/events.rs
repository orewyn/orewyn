//! `test:defines`: a plugin that defines `test:defines/step`, raises it once,
//! decides it, applies it and reacts to it. The MOTD shows what apply and
//! react saw.

use alloc::format;
use alloc::string::ToString;
use alloc::vec;

use orewyn_shared::guest::logging_extension::exports::orewyn::plugin::entry::{
    TickInput, TickOutput,
};
use orewyn_shared::guest::logging_extension::orewyn::plugin::types::{
    BatchDecisions, Body, Command, Decision, FieldResult, ItemDecisions, Op, RaiseEvent, Value,
    Verdict,
};

use crate::{PingDecision, ping_batch, text};

const STEP: &str = "test:defines/step";

/// The `count` that the payload of the event turned into, at apply and at react.
#[derive(Default)]
pub struct Seen {
    raised: bool,
    applied: i64,
    reacted: i64,
}

fn count(fields: &[FieldResult]) -> i64 {
    match fields
        .iter()
        .find(|f| f.field == "count")
        .map(|f| &f.values[..])
    {
        Some([Value::Int(n), ..]) => *n,
        _ => 0,
    }
}

impl Seen {
    pub fn run(&mut self, input: &TickInput, out: &mut TickOutput) {
        if let Some(apply) = &input.apply {
            self.applied = count(&apply.fields);
            out.verdict = Some(Verdict { failed_check: None });
        } else if !input.decide.is_empty() {
            // Decide twice the payload byte, so the count can only come from the event.
            for batch in input.decide.iter().filter(|b| b.event == STEP) {
                let items = batch
                    .items
                    .iter()
                    .map(|i| {
                        let n = match &i.body {
                            Body::Custom(p) => i64::from(p.first().copied().unwrap_or(0)),
                            _ => 0,
                        };
                        ItemDecisions {
                            decisions: vec![Decision {
                                field: "count".to_string(),
                                op: Op::Set(Value::Int(n * 2)),
                            }],
                        }
                    })
                    .collect();
                out.decided.push(BatchDecisions {
                    event: STEP.to_string(),
                    items,
                });
            }
            out.decided.extend(ping_batch(input, |_| PingDecision {
                motd: Some(text(&format!(
                    "applied {} reacted {}",
                    self.applied, self.reacted
                ))),
                ..PingDecision::default()
            }));
        } else if let Some(r) = input.react.iter().find(|r| r.event == STEP) {
            self.reacted = count(&r.fields);
        } else if !self.raised {
            self.raised = true;
            out.commands.push(Command::Raise(RaiseEvent {
                event: STEP.to_string(),
                payload: vec![3],
            }));
        }
    }
}
