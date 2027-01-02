//! NPCs in view: the entities that stand for them, and what they are dressed in and do
//! ([ADR-0206](../../../../docs/adr/ADR-0206-player-npcs.md),
//! [ADR-0376](../../../../docs/adr/ADR-0376-npcs-are-clicked-dressed-and-animated.md)).

mod split;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::{EquipmentSlot, Equipped, Hand, Hurt, NpcLook, SwingAnimation, Tracked};
use uuid::Uuid;

use super::outbox::Outbox;
use super::scene::{Player, Scene, input, turned};
use super::source::Source;
use crate::kernel::entity_tracking::{EntityKind, Flags, Tracker};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{NpcGesture, NpcKey};

/// What tracking keeps about NPCs.
#[derive(Debug, Default)]
pub(crate) struct NpcViews {
    /// The entity ID, look and equipment of each NPC. A new look is a new entity.
    shown: BTreeMap<String, Shown>,
    /// What plugins asked NPCs to do since the last pass.
    gestures: BTreeMap<(NpcKey, Kind, Option<EntityId>), NpcGesture>,
    /// The NPCs whose equipment changed, by world, with every slot that did.
    redressed: Vec<(String, EntityId, Vec<Equipped>)>,
}

/// The NPCs of one world that are shown.
type Shown = BTreeMap<Uuid, (EntityId, Arc<NpcLook>, Vec<Equipped>)>;

/// What a gesture replaces: the last of a kind wins, so a viewer gets at most one of
/// each for an NPC in a tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    SwingMain,
    SwingOff,
    Hurt,
    Turn,
}

impl NpcViews {
    /// Keeps what an NPC does until the next pass.
    pub(crate) fn gesture(&mut self, key: NpcKey, gesture: NpcGesture) {
        let (kind, viewer) = match gesture {
            NpcGesture::Swing(Hand::Main) => (Kind::SwingMain, None),
            NpcGesture::Swing(Hand::Off) => (Kind::SwingOff, None),
            NpcGesture::Hurt => (Kind::Hurt, None),
            NpcGesture::Turn(viewer, ..) => (Kind::Turn, Some(viewer)),
        };
        self.gestures.insert((key, kind, viewer), gesture);
    }

    /// The entity ID that an NPC is shown with.
    pub(crate) fn id(&self, uuid: Uuid) -> Option<EntityId> {
        let mut worlds = self.shown.values();
        worlds
            .find_map(|shown| shown.get(&uuid))
            .map(|(id, ..)| *id)
    }

    /// The look of the NPC that is shown as `entity`.
    pub(super) fn look(&self, entity: EntityId) -> Option<(Uuid, &NpcLook)> {
        let mut shown = self.shown.values().flatten();
        shown
            .find(|(_, (id, ..))| *id == entity)
            .map(|(uuid, (_, look, _))| (*uuid, &**look))
    }
}

/// What the slots of `new` hold, and `None` for each that only `old` filled.
fn changed(old: &[Equipped], new: &[Equipped]) -> Vec<Equipped> {
    let filled: Vec<EquipmentSlot> = new.iter().map(|(slot, _)| *slot).collect();
    let emptied = old.iter().filter(|(slot, _)| !filled.contains(slot));
    emptied
        .map(|(slot, _)| (*slot, None))
        .chain(new.iter().filter(|e| !old.contains(e)).cloned())
        .collect()
}

impl State {
    /// Only worlds with a player have anyone to show their NPCs to.
    pub(super) fn add_npcs(&mut self, players: &[Player], scenes: &mut BTreeMap<String, Scene>) {
        let worlds: BTreeSet<&str> = players.iter().map(|p| p.world.as_str()).collect();
        let mut kept = BTreeMap::<String, Shown>::new();
        for world in worlds {
            let scene = scenes.entry(world.to_owned()).or_default();
            for (uuid, npc) in self.npcs.of(world) {
                let old = self
                    .tracking
                    .npcs
                    .shown
                    .get(world)
                    .and_then(|w| w.get(uuid));
                let old = old.filter(|(_, look, _)| *look == npc.look);
                let id = old.map_or_else(|| self.store.reserve(), |(id, ..)| *id);
                if let Some((.., equipment)) = old
                    && *equipment != npc.equipment
                {
                    let slots = changed(equipment, &npc.equipment);
                    // The protocol has no packet for no slot.
                    if !slots.is_empty() {
                        let redressed = &mut self.tracking.npcs.redressed;
                        redressed.push((world.to_owned(), id, slots));
                    }
                }
                let kept_npc = (id, Arc::clone(&npc.look), npc.equipment.clone());
                kept.entry(world.to_owned())
                    .or_default()
                    .insert(*uuid, kept_npc);
                let [yaw, pitch] = npc.rotation;
                let kind = npc.look.form.kind.and_then(|k| EntityKind(k).info());
                let kind = kind.map_or("player", |k| k.name);
                let mut i = turned(input(id, kind, npc.position), yaw, pitch);
                i.flags = Flags::ON_GROUND;
                scene.add(i, Source::Npc(*uuid, npc.clone()));
            }
        }
        self.tracking.npcs.shown = kept;
    }

    /// Tells those who see an NPC of `world` what changed on it and what it does. It
    /// follows the spawns of the same tick.
    pub(super) fn tell_npcs(&self, world: &str, tracker: &Tracker, out: &mut Outbox) {
        for (of, id, slots) in &self.tracking.npcs.redressed {
            if of == world {
                for &client in tracker.watchers(*id) {
                    let slots = slots.clone();
                    out.then(client, Tracked::Equipment { id: id.0, slots });
                }
            }
        }
        let gestures = self.tracking.npcs.gestures.iter();
        for ((key, ..), gesture) in gestures.filter(|((key, ..), _)| key.world == world) {
            let Some(uuid) = self.npcs.uuid(&key.world, &key.plugin, key.number) else {
                continue;
            };
            let Some(id) = self.tracking.npcs.id(uuid) else {
                continue;
            };
            // A client can only swing the arm of a living entity.
            if matches!(gesture, NpcGesture::Swing(_)) && !self.npcs.is_living(uuid) {
                continue;
            }
            let (only, what) = match *gesture {
                NpcGesture::Swing(hand) => (
                    None,
                    Tracked::Swing {
                        id: Some(id.0),
                        hand,
                        animation: SwingAnimation::default(),
                    },
                ),
                NpcGesture::Hurt => {
                    let hurt = Hurt {
                        kind: "minecraft:generic".to_owned(),
                        attacker: None,
                        critical: None,
                    };
                    (None, Tracked::Hurt { id: id.0, hurt })
                }
                NpcGesture::Turn(viewer, yaw, pitch) => (
                    Some(viewer),
                    Tracked::Turn {
                        id: id.0,
                        yaw,
                        pitch,
                    },
                ),
            };
            for &client in tracker.watchers(id) {
                if only.is_none_or(|viewer| viewer == client) {
                    out.then(client, what.clone());
                }
            }
        }
    }

    /// Forgets what was told in this pass.
    pub(super) fn npcs_told(&mut self) {
        self.tracking.npcs.gestures.clear();
        self.tracking.npcs.redressed.clear();
    }
}
