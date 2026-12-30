//! What the mobs of a plugin are told of loose items and of clicks.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::mobs::{
    ITEMS_RANGE, MOB_ITEMS, MobClick, MobItem, MobStack, are_item_names,
};

use super::around::Around;
use crate::kernel::entities::clicked::Clicked;
use crate::kernel::entities::{Entity, Role};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::appearance::variant_of;

/// What `e` holds in its main hand.
pub(super) fn main_hand(e: &Entity) -> Option<MobStack> {
    let stack = e.gear.as_ref()?.get(EquipmentSlot::MainHand)?;
    Some(MobStack {
        item: stack.kind.name.clone(),
        count: stack.count,
    })
}

/// The name of the variant that `e` was given.
pub(super) fn variant(e: &Entity) -> Option<String> {
    variant_of(e.kind.info()?.name, &e.metadata).map(str::to_owned)
}

/// The first `most` of `all` within `range` of `feet`, the nearest first. `all` gives where
/// each is and what orders those that are as near.
pub(super) fn nearest<'a, T: Clone + 'a>(
    all: impl Iterator<Item = ([f64; 3], u128, &'a T)>,
    feet: [f64; 3],
    range: f64,
    most: usize,
) -> Vec<T> {
    let far = |at: [f64; 3]| (0..3).map(|i| (at[i] - feet[i]).powi(2)).sum::<f64>();
    let mut near: Vec<(f64, u128, &T)> = all
        .map(|(at, id, one)| (far(at), id, one))
        .filter(|&(far, ..)| far <= range * range)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let near = near.into_iter().take(most);
    near.map(|(.., one)| one.clone()).collect()
}

impl Entity {
    /// The items that it looks for: those that its mind gave it, or else `of_type`.
    pub(in crate::entities) fn wants_among<'a>(&'a self, of_type: &'a [String]) -> &'a [String] {
        self.wants.as_deref().unwrap_or(of_type)
    }
}

impl State {
    /// Has the mob look for `wants` from now on. A list that no type may have is ignored.
    pub(super) fn set_wants(&mut self, id: EntityId, wants: Vec<String>) {
        if are_item_names(&wants)
            && let Some(e) = self.entities.all.get_mut(&id)
        {
            e.wants = Some(wants.into_boxed_slice());
        }
    }
}

impl Around {
    /// The loose items near `feet` that are among `wanted`, the nearest first.
    pub(super) fn items(&self, feet: [f64; 3], wanted: &[String]) -> Vec<MobItem> {
        if wanted.is_empty() {
            return Vec::new();
        }
        let from = (self.loose).partition_point(|i| i.feet.x < feet[0] - ITEMS_RANGE);
        let along = self.loose.iter().skip(from);
        let along = along.take_while(|i| i.feet.x <= feet[0] + ITEMS_RANGE);
        let along = along.filter(|i| wanted.contains(&i.item));
        nearest(
            along.map(|i| (i.feet.into(), i.id, i)),
            feet,
            ITEMS_RANGE,
            MOB_ITEMS,
        )
    }
}

impl State {
    /// The loose items of a world that a type among `ids` wants, by where they are along x.
    pub(super) fn wanted_items(&mut self, world: &str, ids: &[EntityId]) -> Vec<MobItem> {
        let mobs = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.mobs.clone());
        let Some(mobs) = mobs else {
            return Vec::new();
        };
        let lying = self.entities.all.with_in(world, Role::Loose);
        let wanted: BTreeSet<&String> = (ids.iter())
            .filter_map(|id| self.entities.all.get(id))
            .filter_map(|e| Some(e.wants_among(mobs.wants(e.kind.info()?.name))))
            .flatten()
            .collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        let mut loose: Vec<MobItem> = (lying.into_iter())
            .filter_map(|id| {
                let e = self.entities.all.get(&id)?;
                let loose = e.loose.as_ref().filter(|l| l.delay == 0)?;
                let stack = loose.item().filter(|s| wanted.contains(&s.kind.name))?;
                Some(MobItem {
                    id: e.uuid.as_u128(),
                    feet: e.position.into(),
                    item: stack.kind.name.clone(),
                    count: stack.count,
                })
            })
            .collect();
        loose.sort_by(|a, b| a.feet.x.total_cmp(&b.feet.x));
        loose
    }

    /// The clicks on the mobs `ids`, as their minds are told.
    pub(super) fn clicked_by(
        &self,
        ids: &[EntityId],
        clicks: &BTreeMap<EntityId, Clicked>,
    ) -> BTreeMap<EntityId, MobClick> {
        ids.iter()
            .filter_map(|&id| {
                let click = clicks.get(&id)?;
                let player = self.uuid_of(click.player)?.as_u128();
                let item = click.item.clone();
                Some((id, MobClick { player, item }))
            })
            .collect()
    }
}
