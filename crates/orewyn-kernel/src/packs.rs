//! The resource packs that plugins sent, by player, so that a plugin that
//! stops takes its own along, and what else plugins have a client show
//! ([ADR-0341](../../../docs/adr/ADR-0341-plugin-resource-packs.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::links::PluginLinks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::Op;
use crate::model::{PackCommand, PackOffer, PlayerCommand};

mod data_swap;
pub use crate::kernel::chunks::{Replaced, Reprovided};
pub use data_swap::{CommandTags, DataSet, PACKS_SENDER, Swap};

/// A change that a plugin asked for.
#[derive(Debug)]
pub enum PackChange {
    /// Offer a pack.
    Push(Box<PackOffer>),
    /// Take the pack with this number away.
    Pop(u8),
}

/// The numbers of the packs that each plugin has at each player.
#[derive(Debug, Default)]
pub(crate) struct PluginPacks(BTreeMap<EntityId, BTreeSet<(String, u8)>>);

/// What plugins have clients show beside the game.
#[derive(Debug, Default)]
pub(crate) struct Offered {
    pub(crate) links: PluginLinks,
    pub(crate) packs: PluginPacks,
}

impl Offered {
    pub(crate) fn forget(&mut self, player: EntityId) {
        self.links.forget(player);
        self.packs.0.remove(&player);
    }
}

impl State {
    /// Applies a request about the pause links or a resource pack.
    pub(crate) fn apply_offer(&mut self, op: Op) {
        match op {
            Op::ServerLinks {
                plugin,
                player,
                links,
            } => self.apply_links(&plugin, player, links),
            Op::ResourcePack {
                plugin,
                player,
                change,
            } => self.apply_pack(plugin, player, change),
            _ => {}
        }
    }

    /// Applies what a plugin asked for.
    pub(crate) fn apply_pack(&mut self, plugin: String, player: EntityId, change: PackChange) {
        // The player may have left, or the plugin stopped, in the meantime.
        if !self.plugin_runs(&plugin) || !self.clients.contains_key(&player) {
            return;
        }
        let command = match change {
            PackChange::Push(offer) => {
                let packs = self.offered.packs.0.entry(player).or_default();
                packs.insert((plugin.clone(), offer.number));
                PackCommand::Push { plugin, offer }
            }
            PackChange::Pop(number) => {
                let key = (plugin, number);
                if !self
                    .offered
                    .packs
                    .0
                    .get_mut(&player)
                    .is_some_and(|p| p.remove(&key))
                {
                    return;
                }
                let (plugin, number) = key;
                PackCommand::Pop { plugin, number }
            }
        };
        self.send_command(player, PlayerCommand::ResourcePack(command));
    }

    /// Takes away the packs of a plugin that stops running.
    pub(crate) fn drop_packs(&mut self, plugin: &str) {
        let mut dropped = Vec::new();
        for (player, packs) in &mut self.offered.packs.0 {
            packs.retain(|(p, number)| {
                let gone = p == plugin;
                if gone {
                    dropped.push((*player, *number));
                }
                !gone
            });
        }
        for (player, number) in dropped {
            let plugin = plugin.to_owned();
            let command = PackCommand::Pop { plugin, number };
            self.send_command(player, PlayerCommand::ResourcePack(command));
        }
    }
}
