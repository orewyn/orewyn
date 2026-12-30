//! The swap after a reload of the data packs. All of it is read beside the ticks, and the
//! kernel switches to it between two of them
//! ([ADR-2267](../../../docs/adr/ADR-2267-plugins-reload-the-data-packs.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::facts::Facts;

use crate::kernel::chunks::{Reprovided, replace};
use crate::kernel::combat::CombatData;
use crate::kernel::path::PathStates;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{DialogIds, Job};
use crate::model::function::Functions;
use crate::model::item::ItemData;
use crate::model::{HostReply, Input, PlayerCommand, Tags};

/// The sender of the answer of a reload, as the plugin that asked sees it.
pub const PACKS_SENDER: &str = "host:data-packs/manage";

/// The tags that commands and game logic of the kernel read.
#[derive(Debug, Default)]
pub struct CommandTags {
    /// The block tags.
    pub block: BTreeMap<String, BTreeSet<String>>,
    /// The entity type tags.
    pub entity: BTreeMap<String, BTreeSet<String>>,
    /// The biome tags.
    pub biome: BTreeMap<String, BTreeSet<String>>,
    /// The point of interest tags.
    pub poi: BTreeMap<String, BTreeSet<String>>,
    /// The dialog tags, in the order of their files.
    pub dialog: BTreeMap<String, Vec<String>>,
}

/// What a reload read, for the kernel to take.
pub struct DataSet {
    /// The tags that clients are sent.
    pub tags: Tags,
    /// The items with the recipes of the new content. The recipes that plugins edited are
    /// built into it again at the swap.
    pub items: Arc<ItemData>,
    /// The combat data.
    pub combat: Arc<CombatData>,
    /// The tags that commands read.
    pub command_tags: CommandTags,
    /// The functions of the packs.
    pub functions: Arc<Functions>,
    /// The facts that `host:registry` answers with.
    pub facts: Arc<dyn Facts>,
    /// What walking mobs and `host:paths` read, when there is path data.
    pub paths: Option<Arc<PathStates>>,
    /// The block behaviour, physics and spawn cycles that read the new tags.
    pub providers: Reprovided,
    /// Keeps the choice and switches what is shared: the packs, the loot tables, the
    /// recipes and the advancements. An error keeps all the old content.
    pub commit: Box<dyn FnOnce() -> Result<(), String> + Send>,
}

impl std::fmt::Debug for DataSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DataSet").finish_non_exhaustive()
    }
}

/// The end of one reload: what it read, or why it failed, and the answer to give.
#[derive(Debug)]
pub struct Swap {
    /// Where the answer goes.
    pub reply: Box<HostReply>,
    /// What was read.
    pub data: Result<Box<DataSet>, String>,
    /// Dropped once the tick has taken this, which frees the host for the next reload.
    pub held: Box<dyn std::any::Any + Send>,
}

impl State {
    /// Sends a player who joins the tags of the last reload. Its configuration had those of
    /// the start of its connection: from before a swap during it, or from a proxy that no
    /// player has passed the new ones yet.
    pub(crate) fn join_tags(&mut self, player: EntityId) {
        if let Some(tags) = self.commands.tags.get() {
            self.send_command(player, PlayerCommand::Tags(Box::new((*tags).clone())));
        }
    }

    /// Takes what a reload read, if one ended, and answers the plugin that asked.
    pub(crate) fn apply_data_swap(&mut self) {
        let Some(Swap {
            mut reply,
            data,
            held: _held,
        }) = self.worlds.take_data_swap()
        else {
            return;
        };
        let done = data.and_then(|data| self.swap_data(*data));
        if let Err(why) = &done {
            tracing::warn!(exception.message = %why, "a reload of the data packs failed");
        }
        // The form of the answer of a job: empty for success.
        reply.bytes = done.err().unwrap_or_default().into_bytes();
        self.job_reply(Input::Computed, Job::Compute, PACKS_SENDER, reply);
    }

    fn swap_data(&mut self, data: DataSet) -> Result<(), String> {
        (data.commit)()?;
        let CommandTags {
            block,
            entity,
            biome,
            poi,
            dialog,
        } = data.command_tags;
        self.commands.block_tags = Arc::new(block);
        self.commands.entity_tags = Arc::new(entity);
        self.commands.biome_tags = Arc::new(biome);
        self.commands.poi_tags = Arc::new(poi);
        self.worlds
            .set_poi_tags(Arc::clone(&self.commands.poi_tags));
        self.commands.dialog_tags = Arc::new(dialog);
        if let Some(dialogs) = self.worlds.dialogs() {
            self.worlds.set_dialogs(DialogIds {
                tags: Arc::clone(&self.commands.dialog_tags),
                ..dialogs
            });
        }
        self.commands.functions = data.functions;
        // Vanilla runs `minecraft:load` again after a reload.
        self.functions.reload();
        self.player_settings.combat = Some(data.combat);
        self.worlds.set_facts(data.facts);
        if let Some(paths) = data.paths {
            self.worlds.set_path_states(paths);
        }
        self.take_providers(&data.providers);
        let tags = Arc::new(data.tags);
        self.commands.tags.set(Arc::clone(&tags));
        let players: Vec<EntityId> = self.clients.keys().copied().collect();
        for player in players {
            self.send_command(player, PlayerCommand::Tags(Box::new((*tags).clone())));
        }
        self.inventories.data = data.items;
        self.share_item_data();
        // Builds the recipes with the edits of the plugins, and tells the recipe books.
        self.apply_recipe_edits();
        Ok(())
    }

    /// Gives every world, and what temporary worlds are made from, the providers that a
    /// reload read again.
    fn take_providers(&mut self, new: &Reprovided) {
        for chunks in self.chunks.values_mut() {
            new.take(&mut chunks.providers);
            if !new.blocks.is_empty() {
                chunks.find_states();
            }
        }
        for blocks in &mut self.templates.blocks {
            replace(blocks, &new.blocks);
        }
        let physics = self.templates.physics.iter_mut();
        for physics in physics.chain(self.player_settings.physics.values_mut()) {
            replace(physics, &new.physics);
        }
        self.worlds
            .set_physics(self.player_settings.physics.clone());
    }
}
