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
use crate::model::appearance::{color_of, is_sheared, variant_of};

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

/// The dye colour of `e`.
pub(super) fn color(e: &Entity) -> Option<String> {
    color_of(e.kind.info()?.name, &e.metadata).map(str::to_owned)
}

/// Whether shears took what `e` grows.
pub(super) fn sheared(e: &Entity) -> bool {
    e.kind
        .info()
        .is_some_and(|k| is_sheared(k.name, &e.metadata))
}

/// Those of `sorted`, which is in the order of `x`, that are within `range` of `at` along it.
pub(super) fn along_x<T>(
    sorted: &[T],
    x: impl Fn(&T) -> f64,
    at: f64,
    range: f64,
) -> impl Iterator<Item = &T> {
    let from = sorted.partition_point(|one| x(one) < at - range);
    let along = sorted.iter().skip(from);
    along.take_while(move |one| x(one) <= at + range)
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
    let order = |a: &(f64, u128, &T), b: &(f64, u128, &T)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    // Only the first `most` are put in order: a crowd is much larger than what one is told.
    if near.len() > most {
        near.select_nth_unstable_by(most, order);
        near.truncate(most);
    }
    near.sort_unstable_by(order);
    near.into_iter().map(|(.., one)| one.clone()).collect()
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
        let along = along_x(&self.loose, |i| i.feet.x, feet[0], ITEMS_RANGE);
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
                let loose = e.loose.as_ref().filter(|l| l.delay <= 0)?;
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

#[cfg(test)]
mod tests {
    use super::nearest;

    #[test]
    fn a_crowd_larger_than_what_is_told_gives_the_nearest_in_order() {
        let crowd: Vec<(f64, u128)> = (0..40_u32)
            .rev()
            .map(|n| (f64::from(n / 2), u128::from(n)))
            .collect();
        let at = |&(x, id): &(f64, u128)| ([x, 0.0, 0.0], id);
        let all = crowd.iter().map(|one| (at(one).0, at(one).1, one));
        let told = nearest(all, [0.0; 3], 10.0, 5);
        let ids: Vec<u128> = told.iter().map(|&(_, id)| id).collect();
        assert_eq!(ids, [0, 1, 2, 3, 4]);
    }
}
