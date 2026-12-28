//! What a mob does with what its mind chose.

use orewyn_shared::world::mobs::{Jet, MobAction};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The entity event that starts a stroke of a squid's tentacles anew.
const STROKE: i8 = 19;

impl State {
    /// Does what vanilla does with `NoAI` too: shows the looks and runs the fuse.
    pub(super) fn act_without_ai(&mut self, id: EntityId, action: &MobAction) {
        // One that an earlier mob of this tick killed does nothing any more.
        let alive = self.entities.all.get(&id);
        if alive.is_none_or(|e| e.wounds.is_dying()) {
            return;
        }
        if !action.looks.is_empty() {
            self.dress(id, &action.looks);
        }
        if let Some(fuse) = action.fuse {
            self.fuse(id, fuse);
        }
    }

    /// Does what the mind of `id` chose in this tick.
    pub(super) fn act(&mut self, id: EntityId, action: MobAction) {
        self.act_on_riders(id, &action);
        // The client of its rider moves it.
        let reined = self.is_reined(id);
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        // One that an earlier mob of this tick killed does nothing any more.
        if e.wounds.is_dying() {
            return;
        }
        if reined {
            if !action.looks.is_empty() {
                self.dress(id, &action.looks);
            }
            return;
        }
        if let Some(to) = action.teleport {
            (e.position, e.velocity) = (to, [0.0; 3]);
        }
        e.rotation = [action.yaw, action.head[1]];
        e.head = Some(action.head[0]);
        match action.jet {
            Some(Jet::Starts) => self.tracking.status(e.world().clone(), id, STROKE),
            Some(Jet::Push(velocity)) => e.velocity = velocity,
            Some(Jet::Glide) => e.velocity = e.velocity.map(|v| v * 0.9),
            None => {}
        }
        if let Some(body) = &mut e.living {
            body.drive = Some(action.drive);
        }
        self.choose_target(id, action.target);
        self.act_with_items(id, action.wants, action.throw_item, action.take);
        if !action.looks.is_empty() {
            self.dress(id, &action.looks);
        }
        self.act_on_young(id, action.mate, action.baby.as_deref(), action.duplicate);
        if action.gathered {
            self.set_nectar(id, true);
        }
        if let Some(hive) = action.enter
            && let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone())
        {
            self.enter_hive(&world, hive, id);
        }
        if let Some(step) = action.graze {
            self.graze(id, step);
        }
        if let Some(step) = action.curl {
            self.curl(id, step);
        }
        if let Some(power) = action.hop {
            self.hop(id, power);
        }
        if action.lays {
            self.lay(id);
        }
        if let Some(fuse) = action.fuse {
            self.fuse(id, fuse);
        }
        if let Some(strike) = action.door {
            self.strike_door(id, strike);
        }
        if let Some(attack) = action.attack {
            self.mob_attack(id, attack);
        }
    }

    /// What the mob looks for, throws and takes.
    fn act_with_items(
        &mut self,
        id: EntityId,
        wants: Option<Vec<String>>,
        throw: Option<[f64; 3]>,
        take: Option<u128>,
    ) {
        if let Some(wants) = wants {
            self.set_wants(id, wants);
        }
        self.mob_carry(id, throw, take);
    }

    /// The baby that the mob has, and the copy that it makes of itself.
    fn act_on_young(&mut self, id: EntityId, mate: Option<u128>, baby: Option<&str>, copy: bool) {
        if let Some(mate) = mate {
            self.breed(id, mate, baby);
        }
        if copy {
            self.duplicate(id);
        }
    }

    /// What the mind says of the mob as a mount. It comes first: a thrown rider no longer
    /// moves it.
    fn act_on_riders(&mut self, id: EntityId, action: &MobAction) {
        if let Some(attributes) = action.attributes {
            self.give_attributes(id, attributes);
        }
        if action.tames {
            self.break_in(id);
        }
        if action.throws {
            self.balks(id);
            self.throw_off(id);
        }
    }
}
