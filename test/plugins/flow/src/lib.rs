//! `test:flow` keeps what `orewyn:world/item-flow` says. Hotbar slot 7 tells the player each flow
//! since the last time, how many of each item the flows add up to and then `end`; slot 8 gives a
//! gift.
#![no_std]
extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::events::{ItemFlow, ItemOwner, PlayerHeldSlot, Reaction};
use orewyn::prelude::*;

#[orewyn::plugin(id = "test:flow")]
#[derive(Default)]
struct Flow {
    /// Made less destroyed, by item.
    totals: BTreeMap<String, i64>,
    heard: Vec<String>,
}

fn kind(owner: Option<&ItemOwner>) -> &'static str {
    match owner {
        None => "nothing",
        Some(ItemOwner::Player(_)) => "player",
        Some(ItemOwner::Entity(_)) => "entity",
        Some(ItemOwner::Block { .. }) => "block",
        Some(_) => "other",
    }
}

#[orewyn::handlers(id = "test:flow")]
impl Flow {
    #[orewyn::react("orewyn:world/item-flow")]
    fn flowed(&mut self, _ctx: &mut Ctx, event: &Reaction<'_, ItemFlow>) {
        let flow = event.event;
        let total = self.totals.entry(flow.item.clone()).or_default();
        if flow.from.is_none() {
            *total += i64::from(flow.count);
        }
        if flow.to.is_none() {
            *total -= i64::from(flow.count);
        }
        self.heard.push(format!(
            "flow {:?} {} {} {}>{}",
            flow.cause,
            flow.item,
            flow.count,
            kind(flow.from.as_ref()),
            kind(flow.to.as_ref()),
        ));
    }

    #[orewyn::react("orewyn:player/held-slot")]
    fn picked(&mut self, ctx: &mut Ctx, event: &Reaction<'_, PlayerHeldSlot>) {
        let player = event.event.player;
        let told = match event.event.slot {
            7 => {
                let totals = self.totals.iter().filter(|(_, n)| **n != 0);
                let mut lines = core::mem::take(&mut self.heard);
                lines.extend(totals.map(|(item, n)| format!("total {item} {n}")));
                lines.push("end".into());
                lines.iter().try_for_each(|line| ctx.tell(player, line))
            }
            8 => ctx.give_items(player, &[Item::new("diamond").count(3)]),
            _ => Ok(()),
        };
        if let Err(e) = told {
            ctx.warn(e.message());
        }
    }
}
