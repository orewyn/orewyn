//! The entities that sit on the shoulders of players. A plugin puts them there and takes them
//! off; the instance keeps, saves and shows them
//! ([ADR-2508](../../../docs/adr/ADR-2508-a-plugin-puts-parrots-on-shoulders.md)).

use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Shoulders;

/// Which way a plugin moves what sits on a shoulder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ShoulderMove {
    /// The parrot with this UUID goes onto it.
    On(Uuid),
    /// What sits on it comes back into the world, here.
    Off([f64; 3]),
}

/// One side of [`Shoulders`].
fn side(shoulders: &mut Shoulders, left: bool) -> &mut Option<Vec<u8>> {
    let [on_left, on_right] = shoulders;
    if left { on_left } else { on_right }
}

impl State {
    /// Gives a player who joins what a save kept on its shoulders.
    pub(crate) fn join_shoulders(&mut self, player: EntityId, saved: Option<&Shoulders>) {
        if let Some(saved) = saved.filter(|s| s.iter().any(Option::is_some)) {
            self.set_shoulders(player, saved.clone());
        }
    }

    pub(crate) fn saved_shoulders(&self, player: EntityId) -> Shoulders {
        let inventory = self.inventories.players.get(&player);
        inventory.map(|i| i.shoulders.clone()).unwrap_or_default()
    }

    /// Keeps what sits on a player's shoulders and shows it to every client.
    fn set_shoulders(&mut self, player: EntityId, shoulders: Shoulders) {
        let format = self.inventories.data.format.as_ref();
        let shown = shoulders.each_ref().map(|rider| {
            let rider = rider.as_deref()?;
            format?.parrot_variant(rider)
        });
        self.inventory(player).shoulders = shoulders;
        self.body(player).stance.shoulders = shown;
        self.resend_stance(player);
    }

    /// A plugin moves a parrot of `world` onto a shoulder of a player there, or what sits
    /// on it back.
    pub(crate) fn plugin_shoulder(
        &mut self,
        world: &str,
        player: EntityId,
        left: bool,
        way: ShoulderMove,
    ) {
        if self.members.get(&player).is_none_or(|w| w != world) {
            return;
        }
        match way {
            ShoulderMove::On(uuid) => self.perch(world, uuid, player, left),
            ShoulderMove::Off(at) => self.unperch(world, player, left, at),
        }
    }

    /// Nothing happens to another entity than a parrot, to one that carries or rides, or
    /// where the shoulder is taken.
    fn perch(&mut self, world: &str, uuid: Uuid, player: EntityId, left: bool) {
        if self.deaths.is_dead(player) {
            return;
        }
        let mut shoulders = self.saved_shoulders(player);
        let Some(id) = self.any_by_uuid(uuid) else {
            return;
        };
        let parrot = self.entities.all.get(&id).is_some_and(|e| {
            let kind = e.kind.info().map(|k| k.name);
            kind == Some("parrot")
                && e.world() == world
                && e.vehicle.is_none()
                && e.riders.is_empty()
                && !e.wounds.is_dying()
        });
        if !parrot || side(&mut shoulders, left).is_some() {
            return;
        }
        // Its lead stays outside.
        self.release(id);
        let Some((record, format)) = self.record(id).zip(self.inventories.data.format.as_ref())
        else {
            return;
        };
        let Some(rider) = format.stow_rider(&record) else {
            return;
        };
        *side(&mut shoulders, left) = Some(rider);
        self.forget_scores(id);
        self.unload_with_riders(id);
        self.set_shoulders(player, shoulders);
    }

    /// What sits on the shoulder stays there when it cannot come back.
    fn unperch(&mut self, world: &str, player: EntityId, left: bool, at: [f64; 3]) {
        let mut shoulders = self.saved_shoulders(player);
        let format = self.inventories.data.format.as_ref();
        let rider = side(&mut shoulders, left).as_deref();
        let Some(saved) = format.zip(rider).and_then(|(f, r)| f.unstow_rider(r, at)) else {
            return;
        };
        if self.revive_entity(world, None, saved).is_err() {
            tracing::warn!("what sits on a shoulder cannot be read");
            return;
        }
        *side(&mut shoulders, left) = None;
        self.set_shoulders(player, shoulders);
    }
}
