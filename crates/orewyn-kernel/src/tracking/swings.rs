//! The swings of arms that others see, and those that a player sees of its own because a
//! plugin asked for them ([ADR-2856](../../../../docs/adr/ADR-2856-plugins-swing-any-living-entity.md)).

use super::body::Bodies;
use super::deliver::Outbox;
use super::scene::Scene;
use super::source::Source;
use crate::kernel::entity_tracking::Tracker;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Hand, SwingAnimation, Tracked};

fn swung(id: Option<u64>, hand: Hand, animation: SwingAnimation) -> Tracked {
    Tracked::Swing {
        id,
        hand,
        animation,
    }
}

impl Bodies {
    pub(super) fn tell_swings(&self, scene: &Scene, tracker: &Tracker, out: &mut Outbox) {
        for &(id, off) in &self.swings {
            let hand = if off { Hand::Off } else { Hand::Main };
            let animation = SwingAnimation::default();
            out.watched(scene, tracker, id, || swung(Some(id.0), hand, animation));
        }
        for &(id, hand, animation) in &self.asked {
            out.watched(scene, tracker, id, || swung(Some(id.0), hand, animation));
            if matches!(scene.sources.get(&id), Some(Source::Player(..))) {
                out.then(id, swung(None, hand, animation));
            }
        }
    }
}

impl State {
    /// Shows the others that a player swung an arm.
    pub(crate) fn swing(&mut self, player: EntityId, hand: Hand) {
        let off = hand == Hand::Off;
        self.tracking.bodies.swings.insert((player, off));
        self.melee_swung(player);
    }

    /// Plays a swing that a plugin asked for on a living entity or a player.
    pub(crate) fn show_swing(&mut self, id: EntityId, hand: Hand, animation: SwingAnimation) {
        self.tracking.bodies.asked.push((id, hand, animation));
    }
}
