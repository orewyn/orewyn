//! What a villager does when a player uses it, and what a trade gives it and the player.
//!
//! `ponytail:` no offer is restocked and demand is not worked out again, as that happens at a
//! villager's job site, and gossip and the hero effect move no price. Upgrade path:
//! [#1326](https://github.com/orewyn/orewyn/issues/1326) and
//! [#1327](https://github.com/orewyn/orewyn/issues/1327).

use orewyn_shared::world::ticks::TickRandom;
use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{Merchant, Offer};
use crate::model::{Deed, DeedItem, GameMode, Hand, SoundCategory};
use orewyn_contracts::Part;

/// Keeps the draws of a villager apart from other draws.
const SALT: u64 = 0x7472_6164;

impl State {
    /// The trade of the villager `id`.
    pub(crate) fn merchant_of(&self, id: EntityId) -> Option<Merchant> {
        let e = self.entities.all.get(&id)?;
        let items = &self.player_settings.items;
        let format = items.format.as_ref()?;
        format.merchant(&items.table, &e.kept.as_deref()?.nbt)
    }

    /// Writes the trade of the villager `id` into its NBT, which is saved with it, and shows
    /// its level.
    fn keep_merchant(&mut self, id: EntityId, merchant: &Merchant) {
        let Some(format) = self.player_settings.items.format.clone() else {
            return;
        };
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let Some(kept) = e.kept.as_mut() else {
            return;
        };
        kept.nbt = format.with_merchant(&kept.nbt, merchant);
        let looks = format.appearance("villager", &kept.nbt);
        e.describe(looks);
    }

    /// Returns whether `target` is a villager, which then opens its screen or shakes its
    /// head.
    pub(crate) fn trade_with(&mut self, player: EntityId, target: EntityId, hand: Hand) -> bool {
        let Some(e) = self.entities.all.get(&target) else {
            return false;
        };
        // A plugin's mob trades as its plugin says, through `host:menus`. With the part off,
        // every villager does.
        let villager = self.cfg.parts.on(Part::Trading)
            && e.owner.is_none()
            && e.kind.info().is_some_and(|k| k.name == "villager");
        if !villager || e.wounds.is_dying() || self.mode_of(player) == GameMode::Spectator {
            return false;
        }
        let (world, at, baby) = (e.world().clone(), e.position, e.life.is_baby());
        if !self
            .merchant_box(player, &world, target)
            .is_some_and(|hit| self.use_reaches(player, hit))
            || self.is_trading(player, target)
        {
            return false;
        }
        let merchant = self.merchant_of(target).filter(Merchant::trades);
        let Some(mut merchant) = merchant.filter(|_| !baby) else {
            if hand == Hand::Main && !baby {
                self.interacted(player, "talked_to_villager");
            }
            self.shake_head(&world, at);
            return true;
        };
        if merchant.offers.is_none() {
            merchant.offers = Some(self.draw_offers(target, &merchant));
            self.keep_merchant(target, &merchant);
        }
        if hand == Hand::Main {
            self.interacted(player, "talked_to_villager");
        }
        if merchant.offers.as_ref().is_none_or(Vec::is_empty) {
            self.shake_head(&world, at);
        } else {
            self.open_merchant(player, target);
        }
        true
    }

    fn shake_head(&mut self, world: &str, at: [f64; 3]) {
        let category = SoundCategory::Neutral;
        self.sound_near(world, at, "entity.villager.no", category, (1.0, 1.0));
    }

    fn draw_offers(&self, id: EntityId, merchant: &Merchant) -> Vec<Offer> {
        let mut random = TickRandom::new(&[SALT, self.tick, id.0, merchant.level.into()]);
        self.inventories.data.trades.draw(merchant, |below| {
            let below = u32::try_from(below).unwrap_or(u32::MAX);
            usize::try_from(random.next_below(below)).unwrap_or(0)
        })
    }

    /// Tells the advancements of a trade that a plugin ran with `villager`, which is in the
    /// player's world.
    pub(crate) fn traded_elsewhere(&mut self, player: EntityId, villager: Uuid, item: DeedItem) {
        let Some(villager) = self.type_beside(player, villager) else {
            return;
        };
        self.deed(player, || Deed::Traded { villager, item });
    }

    /// Tells the advancements of gear that a plugin sheared off `mob`, which is in the
    /// player's world.
    pub(crate) fn sheared_elsewhere(&mut self, player: EntityId, mob: Uuid, item: DeedItem) {
        let Some(mob) = self.type_beside(player, mob) else {
            return;
        };
        self.deed(player, || Deed::ShearedEquipment { mob, item });
    }

    /// The type, with its namespace, of the entity `uuid` in the player's world.
    fn type_beside(&self, player: EntityId, uuid: Uuid) -> Option<String> {
        let world = self.members.get(&player);
        let kind = self
            .any_by_uuid(uuid)
            .and_then(|id| self.entities.all.get(&id))
            .filter(|e| Some(e.world()) == world)
            .and_then(|e| e.kind.info());
        kind.map(|k| format!("minecraft:{}", k.name))
    }

    /// Gives the villager and the player what the trades of one click bring. `offers` are
    /// those of the screen after the click, and `done` the ones that were taken.
    pub(crate) fn traded(
        &mut self,
        player: EntityId,
        villager: EntityId,
        offers: Vec<Offer>,
        done: &[usize],
    ) {
        let Some(mut merchant) = self.merchant_of(villager).filter(|_| !done.is_empty()) else {
            return;
        };
        let Some((world, [x, y, z])) = self
            .entities
            .all
            .get(&villager)
            .map(|e| (e.world().clone(), e.position))
        else {
            return;
        };
        merchant.offers = Some(offers);
        for &index in done {
            let Some(offer) = merchant.offers.as_ref().and_then(|o| o.get(index)).cloned() else {
                continue;
            };
            merchant.xp = merchant.xp.saturating_add(offer.xp);
            let mut random = TickRandom::new(&[SALT, self.tick, villager.0, player.0]);
            let mut points = 3 + random.next_below(4);
            if merchant.levels_up() {
                merchant.level += 1;
                let new = self.draw_offers(villager, &merchant);
                merchant.offers.get_or_insert_default().extend(new);
                points += 5;
            }
            if offer.reward_exp {
                self.award_experience(&world, [x, y + 0.5, z], points);
            }
            self.interacted(player, "traded_with_villager");
            self.deed(player, || Deed::Traded {
                villager: "minecraft:villager".to_owned(),
                item: crate::kernel::advancements::item(&offer.result),
            });
        }
        self.keep_merchant(villager, &merchant);
        self.sound_near(
            &world,
            [x, y, z],
            "entity.villager.yes",
            SoundCategory::Neutral,
            (1.0, 1.0),
        );
    }
}
