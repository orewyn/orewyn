//! What completing an advancement gives.

use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::game_rules::SHOW_ADVANCEMENT_MESSAGES;
use serde_json::json;

use crate::kernel::chunks::WorldChunks;
use crate::kernel::events::chain::New;
use crate::kernel::events::wire::Body;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{AdvancementCommand, AdvancementFrame, Announcement, Earned, PlayerCommand};

/// The event that gives the function reward of an advancement.
const REWARD: &str = "orewyn:advancement/reward";

impl State {
    /// Gives what a completed advancement rewards, in vanilla's order, and tells of it.
    pub(super) fn pay(&mut self, player: EntityId, earned: Earned) {
        if earned.experience > 0 {
            self.inventory(player).experience.give(earned.experience);
            self.send_experience(player);
        }
        if let Some(announcement) = earned.announcement {
            self.announce(player, &announcement);
        }
        if !earned.loot.is_empty() {
            self.reward_loot(player, &earned.loot);
        }
        let recipes = earned.recipes.iter().map(String::as_str);
        self.award_recipes(player, recipes);
        if let Some(function) = earned.function {
            self.reward_function(player, &function);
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
                Err(why) => tracing::warn!(%table, "an advancement gives no loot: {why}"),
            }
        }
        let items = std::sync::Arc::clone(&self.inventories.data);
        for s in rolled {
            if let Some(stack) = format.loot_stack(&items.table, &s.item, s.count, &s.components) {
                self.store_or_drop(player, stack);
            }
        }
        self.show_window(player);
    }

    /// Raises `orewyn:advancement/reward`, which the next tick delivers. The payload is
    /// the player's handle and then the function.
    fn reward_function(&mut self, player: EntityId, function: &str) {
        let handle = self.handles.ensure(player);
        let slot = handle.slot.to_le_bytes();
        let generation = handle.generation.to_le_bytes();
        let payload = [&slot[..], &generation, function.as_bytes()].concat();
        let world = self.members.get(&player).cloned().unwrap_or_default();
        let region = self.parts.region_of(player).map(|(_, k)| *k);
        self.deferred.push(New {
            event: REWARD.to_owned(),
            world,
            region,
            body: Body::Custom(payload),
            reply: None,
        });
    }

    fn announce(&mut self, player: EntityId, made: &Announcement) {
        let loaded = self.loaded(player);
        if !loaded
            .0
            .is_some_and(|c| c.game_rules().bool(SHOW_ADVANCEMENT_MESSAGES))
        {
            return;
        }
        let name = self.player_name(player);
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
        let everyone: Vec<_> = self.players.values().copied().collect();
        for other in everyone {
            let message = Box::new(AdvancementCommand::Announce(message.clone()));
            self.send_command(other, PlayerCommand::Advancements(message));
        }
    }
}
