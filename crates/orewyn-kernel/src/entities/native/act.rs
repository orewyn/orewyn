//! What a mob does with what its mind chose.

use orewyn_shared::world::mobs::{Jet, MobAction, MobGesture};

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::block_of;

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
    pub(super) fn act(&mut self, id: EntityId, mut action: MobAction) {
        // What rides something does not move itself: of its answer, only what it looks
        // like and what it turns into count.
        let riding = self
            .entities
            .all
            .get(&id)
            .is_some_and(|e| e.vehicle.is_some());
        if riding {
            self.change_only(id, &action);
            return;
        }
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
            self.change_only(id, &action);
            return;
        }
        if let Some(to) = action.teleport {
            (e.position, e.velocity) = (to.into(), [0.0; 3]);
        }
        e.rotation = [action.yaw, action.head.pitch];
        e.head = Some(action.head.yaw);
        match action.jet {
            Some(Jet::Starts) => self.tracking.status(e.world().clone(), id, STROKE),
            Some(Jet::Push(velocity)) => e.velocity = velocity.into(),
            Some(Jet::Glide) => e.velocity = e.velocity.map(|v| v * 0.9),
            None => {}
        }
        e.living
            .iter_mut()
            .for_each(|body| body.drive = Some(action.drive));
        if let Some(event) = action.level_event {
            self.cue_at_mob(id, event);
        }
        if let Some(gesture) = action.gesture {
            self.gesture(id, gesture);
        }
        self.choose_target(id, action.target);
        self.point_at(id, action.aims, action.heads);
        self.act_with_items(id, &mut action);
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
            self.enter_hive(&world, hive.into(), id);
        }
        if let Some(step) = action.graze {
            self.graze(id, step);
        }
        if let Some(step) = action.curl {
            self.curl(id, step);
        }
        action.hop.into_iter().for_each(|power| self.hop(id, power));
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
        // Last, so that the old mob does what else its mind chose.
        if let Some(kind) = &action.becomes {
            self.become_kind(id, kind);
        }
    }

    /// Plays the level event at the block of the mob.
    fn cue_at_mob(&mut self, id: EntityId, event: i32) {
        if let Some(e) = self.entities.all.get(&id) {
            let (world, at) = (e.world().clone(), block_of(e.position));
            self.level_event(&world, at, event, 0);
        }
    }

    /// Has those who see the mob play the gesture, if its type has it.
    fn gesture(&mut self, id: EntityId, gesture: MobGesture) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return;
        };
        let world = e.world().clone();
        if let Some(event) = gesture.entity_event(kind) {
            self.tracking.status(world, id, event);
            return;
        }
        let why = format!("a `{kind}` has no gesture `{gesture:?}`");
        if let Some((plugin, why)) = self.mob_refusal(&world, why) {
            tracing::warn!(
                plugin.id = %plugin,
                exception.message = %why,
                "the gesture of a mob refused"
            );
        }
    }

    /// Shows the looks and turns the mob, which its mind does not move.
    fn change_only(&mut self, id: EntityId, action: &MobAction) {
        if self
            .entities
            .all
            .get(&id)
            .is_none_or(|e| e.wounds.is_dying())
        {
            return;
        }
        self.point_at(id, action.aims, action.heads);
        if !action.looks.is_empty() {
            self.dress(id, &action.looks);
        }
        if let Some(kind) = &action.becomes {
            self.become_kind(id, kind);
        }
    }

    /// What the mob looks for, throws, uses up, takes and keeps.
    fn act_with_items(&mut self, id: EntityId, action: &mut MobAction) {
        if let Some(wants) = action.wants.take() {
            self.set_wants(id, wants);
        }
        self.mob_carry(
            id,
            action.throw_item.map(Into::into),
            action.consumes,
            action.take,
            action.keep,
        );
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
