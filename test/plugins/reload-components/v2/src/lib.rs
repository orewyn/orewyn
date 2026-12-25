//! Version 2 of the component test plugin: `test:score` has eight bytes, the
//! score and a bonus. `migrate` turns each old row `s` into `(s, 2 * s)`, and
//! the plugin shows the first row: "v2 score S bonus B".
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use orewyn_shared::guest::migrating_plugin::exports::orewyn::lifecycle::migrate::Guest as MigrateGuest;
use orewyn_shared::guest::migrating_plugin::exports::orewyn::lifecycle::state::{
    Entry, Guest as StateGuest,
};
use orewyn_shared::guest::migrating_plugin::exports::orewyn::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::migrating_plugin::orewyn::status::ping::Span;
use orewyn_shared::guest::state::Single;

orewyn_shared::ping_decisions!(migrating_plugin);

struct Scores;

/// The first row as last sent: an unchanged column is not sent again, so a later call has no
/// bytes for it.
static SEEN: Single<Option<(u32, u32)>> = Single::new();

fn word(bytes: &[u8], at: usize) -> u32 {
    bytes
        .get(at..at + 4)
        .and_then(|b| <[u8; 4]>::try_from(b).ok())
        .map_or(0, u32::from_le_bytes)
}

impl Guest for Scores {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: vec![String::from("test:score")],
            contracts: Vec::new(),
        })
    }

    fn start(_context: ScopeContext) -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        let sent = input
            .queries
            .first()
            .and_then(|q| q.columns.first().map(|c| (q.rows, c)))
            // No rows also means no bytes, and shows as zeros.
            .filter(|(rows, c)| *rows == 0 || !c.data.is_empty())
            .map(|(_, c)| (word(&c.data, 0), word(&c.data, 4)));
        let first = SEEN.with(
            || None,
            |seen| {
                *seen = sent.or(*seen);
                *seen
            },
        );
        let text = first.map_or_else(
            || String::from("v2 no scores"),
            |(s, b)| format!("v2 score {s} bonus {b}"),
        );
        let decided = ping_batch(&input, |_| PingDecision {
            motd: Some(vec![Span {
                text: text.clone(),
                color: None,
                style: 0,
                extra: None,
            }]),
            ..PingDecision::default()
        });
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided,
            verdict: None,
        })
    }
}

impl StateGuest for Scores {
    fn save() -> Result<Vec<Entry>, String> {
        Ok(Vec::new())
    }

    fn restore(_from_version: String, _entries: Vec<Entry>) -> Result<(), String> {
        Ok(())
    }
}

impl MigrateGuest for Scores {
    fn migrate(
        component: String,
        from_version: u32,
        rows: u32,
        bytes: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        if component != "test:score" || from_version != 1 {
            return Err(format!(
                "cannot migrate {component} from version {from_version}"
            ));
        }
        let mut out = Vec::new();
        for i in 0..rows as usize {
            let s = word(&bytes, i * 4);
            out.extend_from_slice(&s.to_le_bytes());
            out.extend_from_slice(&(s * 2).to_le_bytes());
        }
        Ok(out)
    }
}

orewyn_shared::guest::migrating_plugin::export!(Scores with_types_in orewyn_shared::guest::migrating_plugin);
