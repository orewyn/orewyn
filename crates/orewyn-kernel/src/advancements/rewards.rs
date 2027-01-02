//! What completing an advancement gives.

use crate::kernel::events::wire::ExperienceCause;
use crate::kernel::item_flow::Cause;
use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::game_rules::SHOW_ADVANCEMENT_MESSAGES;
use serde_json::json;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::Body;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tick::world::Held;
use crate::model::{AdvancementCommand, AdvancementFrame, Announcement, Earned, PlayerCommand};

/// The event that gives the function reward of an advancement.
const REWARD: &str = "orewyn:advancement/reward";

impl State {
    /// Gives what a completed advancement rewards, in vanilla's order, and tells of it.
    pub(crate) fn pay(&mut self, player: EntityId, earned: Earned) {
        if earned.experience > 0 {
            let cause = ExperienceCause::Advancement;
            self.change_experience(player, earned.experience.into(), false, cause);
        }
        // A plugin unlocks what an advancement under `minecraft:` rewards.
        let unlocks = !earned.id.starts_with("minecraft:");
        self.tell_completed(player, earned.id, earned.announcement);
        if !earned.loot.is_empty() {
            self.reward_loot(player, &earned.loot);
        }
        if unlocks {
            let recipes = earned.recipes.iter().map(String::as_str);
            self.award_recipes(player, recipes);
        }
        if let Some(function) = earned.function {
            self.reward_function(player, function);
        }
    }

    fn reward_loot(&mut self, player: EntityId, tables: &[String]) {
        let (Some(format), Some(book), Some(world)) = (
            self.inventories.data.format.clone(),
            self.worlds.loot_book(),
            self.members.get(&player),
        ) else {
            return;
        };
        let Some(seed) = self.chunks.get(world).map(WorldChunks::seed) else {
            return;
        };
        let mut rolled = Vec::new();
        for table in tables {
            match book.reward(world, seed, table) {
                Ok(stacks) => rolled.extend(stacks),
                Err(why) => {
                    tracing::warn!(
                        minecraft.loot_table.id = %table,
                        exception.message = %why,
                        "an advancement gives no loot"
                    );
                }
            }
        }
        let items = std::sync::Arc::clone(&self.inventories.data);
        for s in rolled {
            if let Some(stack) = format.loot_stack(&items.table, &s.item, s.count, &s.components) {
                self.player_flow(player, Some(&stack.kind.name), Cause::Loot);
                self.made_flow(&stack, Cause::Loot);
                self.store_or_drop(player, stack);
            }
        }
        self.show_window(player);
    }

    /// Keeps the function for the next tick, which runs the function of a data pack and
    /// raises `orewyn:advancement/reward`. A reward is paid while the events of a tick or a
    /// command run, so neither can happen from here.
    fn reward_function(&mut self, player: EntityId, function: String) {
        if self.commands.functions.functions.contains_key(&function) {
            self.functions.rewards.push((player, function.clone()));
        }
        if self.watched(REWARD)
            && let Some(watched) = self.advancements.get_mut(&player)
        {
            watched.functions.push(function);
        }
    }

    /// The function rewards that wait, each with where its player is now. The payload is
    /// the player's handle and then the function.
    pub(crate) fn reward_events(&mut self) -> Vec<New> {
        let mut events = Vec::new();
        for (&player, watched) in &mut self.advancements {
            for function in std::mem::take(&mut watched.functions) {
                let handle = self.handles.ensure(player);
                let slot = handle.slot.to_le_bytes();
                let generation = handle.generation.to_le_bytes();
                let payload = [&slot[..], &generation, function.as_bytes()].concat();
                events.push(New {
                    event: REWARD.into(),
                    // Not `world_of`, which borrows the whole state.
                    world: self
                        .world_names
                        .share(self.members.get(&player).map_or("", String::as_str)),
                    body: Body::Custom(payload),
                    reply: None,
                });
            }
        }
        events
    }

    pub(crate) fn announce(&mut self, player: EntityId, made: &Announcement) {
        let loaded = self.loaded(player);
        if !loaded
            .near()
            .is_some_and(|c| c.game_rules().bool(SHOW_ADVANCEMENT_MESSAGES))
        {
            return;
        }
        let name = self.shown_name(player);
        let (kind, color) = match made.frame {
            AdvancementFrame::Task => ("task", "green"),
            AdvancementFrame::Goal => ("goal", "green"),
            AdvancementFrame::Challenge => ("challenge", "dark_purple"),
        };
        let hover =
            json!({ "text": "", "color": color, "extra": [made.title, "\n", made.description] });
        let title = json!({
            "translate": "chat.square_brackets",
            "color": color,
            "with": [made.title],
            "hover_event": { "action": "show_text", "value": hover },
        });
        let message = json!({
            "translate": format!("chat.type.advancement.{kind}"),
            "with": [name, title],
        });
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let message = Box::new(AdvancementCommand::Announce(message));
        let command = PlayerCommand::Advancements(message);
        for other in self.players_of(&world) {
            self.send_command(other, command.clone());
        }
        self.at_step_end(&world, Held::Others(command));
    }
}
