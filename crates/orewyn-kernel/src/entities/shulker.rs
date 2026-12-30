//! The shell of a shulker, as `Shulker` of 26.4.1: its box reaches out of the block side that
//! it sits on as far as it peeks, and a closed one has armour
//! ([ADR-2883](../../../../docs/adr/ADR-2883-the-mind-places-and-opens-a-shulker.md)).
//!
//! `ponytail:` the box is at once as big as the peek asks for, where vanilla opens a step each
//! tick. Upgrade path: the peek so far, kept on the entity.

use std::f64::consts::PI;

use orewyn_shared::world::physics::Aabb;

use super::Entity;
use crate::model::{MetadataValue, SoundCategory};

/// The metadata indices of the side that it sits on and of how far it peeks, in percent.
const FACE: u8 = 16;
const PEEK: u8 = 17;
/// The armour that a closed one has.
const COVERED: f64 = 20.0;

impl Entity {
    fn is_shulker(&self) -> bool {
        self.kind.info().is_some_and(|k| k.name == "shulker")
    }

    fn shown(&self, index: u8) -> Option<&MetadataValue> {
        self.metadata
            .iter()
            .find(|(i, _)| *i == index)
            .map(|(_, v)| v)
    }

    /// How far a shulker peeks, in percent; 0 for one that is closed, `None` for another mob.
    pub(crate) fn peek(&self) -> Option<u8> {
        self.is_shulker().then(|| match self.shown(PEEK) {
            Some(MetadataValue::Byte(v)) => v.unsigned_abs(),
            _ => 0,
        })
    }

    /// The armour of the shell: that of a closed shulker.
    pub(crate) fn shell_armor(&self) -> f64 {
        if self.peek() == Some(0) { COVERED } else { 0.0 }
    }

    /// `body`, the box of its type at its feet, with what its shell adds to it.
    pub(crate) fn opened(&self, mut body: Aabb) -> Aabb {
        let Some(peek) = self.peek() else {
            return body;
        };
        let turn = (0.5 + f64::from(peek) / 100.0) * PI;
        let out = (0.5 - turn.sin() * 0.5) * f64::from(self.scale());
        // Away from the side that it sits on: down, up, north, south, west and east.
        match self.shown(FACE) {
            Some(MetadataValue::Direction(1)) => body.min.y -= out,
            Some(MetadataValue::Direction(2)) => body.max.z += out,
            Some(MetadataValue::Direction(3)) => body.min.z -= out,
            Some(MetadataValue::Direction(4)) => body.max.x += out,
            Some(MetadataValue::Direction(5)) => body.min.x -= out,
            _ => body.max.y += out,
        }
        body
    }
}

impl crate::kernel::tick::State {
    /// Sounds the shell of a shulker that was given the peek `before` and shows another now.
    pub(super) fn sound_shell(&mut self, id: crate::kernel::store::EntityId, before: Option<u8>) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let Some(peek) = e.peek().filter(|&p| Some(p) != before) else {
            return;
        };
        let step = if peek == 0 { "close" } else { "open" };
        let name = format!("entity.shulker.{step}");
        let (world, at) = (e.world().clone(), e.position);
        self.sound_near(&world, at, &name, SoundCategory::Hostile, (1.0, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::kernel::entity_tracking::EntityKind;

    fn shulker(shows: &[(u8, MetadataValue)]) -> Entity {
        let kind = EntityKind::by_name("shulker").unwrap_or(EntityKind(u16::MAX));
        let mut e = Entity::new("world".to_owned(), Uuid::nil(), kind, [0.5, 64.0, 0.5]);
        e.describe(shows.to_vec());
        e
    }

    fn opened(e: &Entity) -> Aabb {
        e.opened(Aabb::of_entity(e.position.into(), 1.0, 1.0))
    }

    #[test]
    fn a_closed_one_has_its_armour_and_the_box_of_its_type() {
        let closed = shulker(&[]);
        assert_eq!(closed.shell_armor().to_bits(), COVERED.to_bits());
        assert_eq!(
            opened(&closed),
            Aabb::of_entity(closed.position.into(), 1.0, 1.0)
        );
    }

    #[test]
    fn an_open_one_reaches_away_from_the_side_that_it_sits_on() {
        let sides = [
            (0, 1, 66.0),
            (1, 1, 63.0),
            (2, 2, 2.0),
            (3, 2, -1.0),
            (4, 0, 2.0),
            (5, 0, -1.0),
        ];
        for (face, axis, end) in sides {
            let open = shulker(&[
                (FACE, MetadataValue::Direction(face)),
                (PEEK, MetadataValue::Byte(100)),
            ]);
            let body = opened(&open);
            let low = [1, 3, 5].contains(&face);
            let edge = if low { body.min } else { body.max };
            let far = <[f64; 3]>::from(edge)[axis];
            assert!((far - end).abs() < 1e-9, "{face}: {body:?}");
            assert_eq!(open.shell_armor().to_bits(), 0.0_f64.to_bits());
        }
    }
}
