//! What players do, told to their advancements
//! ([ADR i0252](../../../docs/adr/i0252-the-kernel-reports-deeds.md)).

use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::game_rules::SHOW_ADVANCEMENT_MESSAGES;
use serde_json::json;
use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{
    AdvancementCommand, AdvancementFrame, Announcement, BlockDeed, Deed, DeedBlock, DeedItem, Doer,
    Earned, PlayerAdvancements, PlayerCommand, Whereabouts,
};

mod watch;

/// The advancements of one player who is online, and what was last seen of them.
pub(crate) struct Watched {
    progress: Box<dyn PlayerAdvancements>,
    /// The player's own slots at the last tick, empty before the first.
    slots: Vec<Option<ItemStack>>,
    /// The blocks that the player stood in at the last tick.
    inside: [Option<u32>; 2],
    /// Where the player was at the last tick.
    last: Option<Whereabouts>,
    /// Where the player left the overworld for the nether.
    left_overworld: Option<Whereabouts>,
}

fn item(stack: &ItemStack) -> DeedItem {
    DeedItem {
        name: stack.kind.name.clone(),
        count: stack.count,
    }
}

impl State {
    pub(crate) fn join_advancements(&mut self, player: EntityId, uuid: Uuid) {
        let store = self.player_settings.advancements.as_ref();
        if let Some(progress) = store.and_then(|s| s.join(uuid)) {
            let watched = Watched {
                progress,
                slots: Vec::new(),
                inside: [None; 2],
                last: None,
                left_overworld: None,
            };
            self.advancements.insert(player, watched);
        }
    }

    pub(crate) fn save_advancements(&self, player: EntityId) -> Result<(), String> {
        let watched = self.advancements.get(&player);
        watched.map_or(Ok(()), |w| w.progress.save())
    }

    /// Where `pos` of the player's world is.
    fn whereabouts(&self, player: EntityId, position: [f64; 3]) -> Option<Whereabouts> {
        let chunks = self.chunks.get(self.members.get(&player)?)?;
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let block = position.map(|v| v.floor() as i32);
        Some(Whereabouts {
            position,
            biome: chunks.biome(block),
            dimension: chunks.dimension_type().to_owned(),
        })
    }

    fn doer(&mut self, player: EntityId) -> Option<Doer> {
        let at = self.parts.positions.get(&player)?.block();
        let at = self.whereabouts(player, at)?;
        let held = self.inventory(player).held().map(item);
        let own = &self.inventory(player).own;
        let slot = |i: usize| own.get(i).and_then(Option::as_ref).map(item);
        // The off hand, then the armour from the head down.
        let equipment = [held, slot(45), slot(5), slot(6), slot(7), slot(8)];
        Some(Doer { at, equipment })
    }

    /// Tells the player's advancements of a deed, and pays what it completed. A player
    /// without advancements costs one lookup.
    pub(crate) fn deed(&mut self, player: EntityId, deed: impl FnOnce() -> Deed) {
        if !self.advancements.contains_key(&player) {
            return;
        }
        let Some(doer) = self.doer(player) else {
            return;
        };
        let Some(watched) = self.advancements.get_mut(&player) else {
            return;
        };
        for earned in watched.progress.happen(&doer, &deed()) {
            self.pay(player, earned);
        }
    }

    fn pay(&mut self, player: EntityId, earned: Earned) {
        if earned.experience > 0 {
            self.inventory(player).experience.give(earned.experience);
            self.send_experience(player);
        }
        if let Some(announcement) = earned.announcement {
            self.announce(player, &announcement);
        }
        let recipes = earned.recipes.iter().map(String::as_str);
        self.award_recipes(player, recipes);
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

    /// A block of the player's world was placed or used. `tool` is the stack that was
    /// held before the use, which may have spent it.
    pub(crate) fn block_deed(
        &mut self,
        player: EntityId,
        how: BlockDeed,
        pos: [i32; 3],
        tool: Option<&ItemStack>,
    ) {
        if !self.advancements.contains_key(&player) {
            return;
        }
        let centre = pos.map(|v| f64::from(v) + 0.5);
        let (Some(block), Some(at)) = (
            self.deed_block(player, pos),
            self.whereabouts(player, centre),
        ) else {
            return;
        };
        let tool = tool.map(item);
        self.deed(player, || Deed::Block {
            how,
            block,
            at,
            tool,
        });
    }

    /// A use turned the held item into `item`, which may be a filled bucket.
    pub(crate) fn bucket_deed(&mut self, player: EntityId, item: String) {
        if item.ends_with("_bucket") {
            self.deed(player, || {
                Deed::FilledBucket(DeedItem {
                    name: item,
                    count: 1,
                })
            });
        }
    }

    /// The block at `pos` took a click with the stack of a hotbar slot; `kept` when
    /// it left the item as it was.
    pub(crate) fn used_deed(&mut self, player: EntityId, pos: [i32; 3], hotbar: u8, kept: bool) {
        let how = if kept {
            BlockDeed::UsedWithoutItem
        } else {
            BlockDeed::ItemUsedOn
        };
        let tool = self.inventory(player).hotbar(hotbar).cloned();
        self.block_deed(player, how, pos, tool.as_ref());
    }

    /// One player's blow hurt another.
    pub(crate) fn hit_deeds(
        &mut self,
        target: EntityId,
        attacker: Option<EntityId>,
        dealt: f32,
        taken: f32,
    ) {
        let hit = |struck| Deed::Hit {
            struck,
            dealt,
            taken,
        };
        self.deed(target, || hit(false));
        if let Some(attacker) = attacker {
            self.deed(attacker, || hit(true));
        }
    }

    fn deed_block(&self, player: EntityId, pos: [i32; 3]) -> Option<DeedBlock> {
        let chunks = self.chunks.get(self.members.get(&player)?)?;
        let state = chunks.state(pos)?;
        let registry = chunks.registry()?;
        Some(DeedBlock {
            name: registry.block_name(state)?.to_owned(),
            state: registry
                .state(state)?
                .pairs()
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .collect(),
        })
    }
}
