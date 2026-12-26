//! A plugin raises only its own events, within the payload limit, on every path.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use common::{manifest, plugin, start_full, until};
use orewyn::kernel::events::chain::MAX_PAYLOAD;
use orewyn::kernel::{Command, EventSettings, PluginSlot, TickInput, TickOutput};
use orewyn::model::WorldSet;
use orewyn::plugin::{CommandDecl, CommandSyntax};

const SALE: &str = "t:shop/sale";
const OWN: &str = "t:thief/own";

/// The payloads that reached the apply hook of a definer: first byte and length.
type Seen = Arc<Mutex<Vec<(u8, usize)>>>;

fn defining(event: &str) -> String {
    format!(
        "[permissions]\nrequest = [\"host:players/read\"]\n\
         [queries.q]\nread = [\"host:player/profile\"]\n\
         [events.\"{OWN}\"]\nreact = true\n\
         [events.defines.\"{event}\"]\n"
    )
}

fn raises(events: &[(&str, u8, usize)]) -> TickOutput {
    TickOutput {
        commands: events
            .iter()
            .map(|&(event, tag, len)| Command::Raise {
                event: event.to_owned(),
                payload: vec![tag; len],
            })
            .collect(),
        ..TickOutput::default()
    }
}

/// A forged sale and an oversized event of its own, both marked with the path.
fn attack(path: u8) -> TickOutput {
    raises(&[(SALE, path, 1), (OWN, path, MAX_PAYLOAD + 1)])
}

fn record(seen: &Seen, input: &TickInput) {
    if let Some(a) = &input.apply {
        let tag = a.payload.first().copied().unwrap_or_default();
        seen.lock().unwrap().push((tag, a.payload.len()));
    }
}

/// Raises one sale of its own, so the test knows that the event arrives.
fn shop(seen: Seen) -> PluginSlot {
    let once = AtomicBool::new(false);
    let body = defining(SALE).replace(&format!("[events.\"{OWN}\"]\nreact = true\n"), "");
    plugin(manifest("t:shop", &body), move |input| {
        record(&seen, input);
        if input.apply.is_none() && !once.swap(true, Ordering::Relaxed) {
            return Ok(raises(&[(SALE, 9, 1)]));
        }
        Ok(TickOutput::default())
    })
    .0
}

/// Attacks from a system call (1), its apply hook (2), a react handler (3) and a
/// command (4).
fn thief(seen: Seen, ran: Arc<AtomicBool>) -> PluginSlot {
    let once = AtomicBool::new(false);
    let mut manifest = manifest("t:thief", &defining(OWN));
    let syntax = CommandSyntax {
        pattern: "forge".to_owned(),
        syntax: Vec::new(),
        omitted: 0,
        permission: None,
        needs_player: false,
    };
    let command = CommandDecl {
        syntaxes: vec![syntax],
        ..CommandDecl::default()
    };
    manifest.commands.insert("forge".to_owned(), command);
    plugin(manifest, move |input| {
        record(&seen, input);
        if let Some(a) = &input.apply {
            return Ok(match a.payload.first() {
                Some(0) => attack(2),
                _ => TickOutput::default(),
            });
        }
        if input.react.iter().any(|r| r.event == OWN) {
            return Ok(attack(3));
        }
        if !input.react.is_empty() {
            ran.store(true, Ordering::Relaxed);
            return Ok(attack(4));
        }
        if !once.swap(true, Ordering::Relaxed) {
            let mut out = attack(1);
            out.commands.extend(raises(&[(OWN, 0, 1)]).commands);
            return Ok(out);
        }
        Ok(TickOutput::default())
    })
    .0
}

#[tokio::test]
async fn a_plugin_raises_only_its_own_events_within_the_limit() {
    let (sales, own) = (Seen::default(), Seen::default());
    let ran = Arc::new(AtomicBool::new(false));
    let slots = vec![
        shop(Arc::clone(&sales)),
        thief(Arc::clone(&own), Arc::clone(&ran)),
    ];
    let run = start_full(slots, WorldSet::default(), 3, EventSettings::default());
    run.link.console("execute run forge".to_owned());
    until(|| ran.load(Ordering::Relaxed)).await;
    until(|| !sales.lock().unwrap().is_empty() && !own.lock().unwrap().is_empty()).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    run.kernel.shutdown();
    assert_eq!(*sales.lock().unwrap(), [(9, 1)], "forged sales arrived");
    assert_eq!(*own.lock().unwrap(), [(0, 1)], "oversized events arrived");
}
