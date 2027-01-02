//! What the part of one world is told of a player of another.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use orewyn_contracts::Resolved;
use orewyn_contracts::contracts::Registry;
use uuid::Uuid;

use crate::kernel::chunks::ChunkWorld;
use crate::kernel::chunks::tests::mock::{Memory, Test};
use crate::kernel::chunks::tests::{providers, settings};
use crate::kernel::combat::Source;
use crate::kernel::inventory::{HOTBAR, Inventory};
use crate::kernel::melee::Blow;
use crate::kernel::portals::Links;
use crate::kernel::region::Position;
use crate::kernel::runner::build_state;
use crate::kernel::split::{EntityTables, PlayerTables, WorldTables};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tick::world::Held;
use crate::kernel::{
    CommandEnv, EventSettings, KernelConfig, KernelParts, KernelStats, PlayerSettings,
    SharedHandles, TemplateWorlds, WorldLimits, Worlds,
};
use crate::model::item::{ItemKind, ItemStack};
use crate::model::{WorldSet, edge_channel};

pub(crate) const HERE: EntityId = EntityId(1);
pub(crate) const AWAY: EntityId = EntityId(2);

fn chunk_world() -> ChunkWorld {
    let generator = Arc::new(Test { calls: 0.into() });
    ChunkWorld {
        providers: providers(&generator, &Arc::new(Memory::default())),
        seed: 7,
        structures: false,
        preset: orewyn_shared::world::Preset::Normal,
        settings: settings(),
        portals: Links::default(),
    }
}

/// A kernel with the worlds `a` and `b`, and in each a player who sneaks and holds a sword.
pub(crate) fn two_worlds() -> State {
    let handles = SharedHandles::new();
    let limits = WorldLimits {
        max_worlds: 2,
        entities: 0,
    };
    let parts = KernelParts {
        events: edge_channel(16, 16, Duration::from_secs(1)).1,
        slots: Vec::new(),
        graph: Resolved::default(),
        registry: Arc::new(Registry::new(Arc::new(handles.clone()))),
        worlds: Arc::new(Worlds::new(handles.clone(), "a".to_owned(), limits)),
        handles,
        world_set: WorldSet::default(),
        chunk_worlds: BTreeMap::from(["a", "b"].map(|w| (w.to_owned(), chunk_world()))),
        templates: TemplateWorlds::default(),
        players: PlayerSettings::default(),
        config: KernelConfig::default(),
        events_settings: EventSettings::default(),
        recording: None,
        commands: CommandEnv::default(),
        reload: None,
    };
    let mut st = build_state(parts, &Arc::new(KernelStats::default()));
    for (player, world) in [(HERE, "a"), (AWAY, "b")] {
        st.players.insert(Uuid::from_u128(player.0.into()), player);
        st.members.insert(player, world.to_owned());
        st.body(player).stance.sneaking = true;
        st.activity.positions.insert(player, position());
        let mut inventory = Inventory::default();
        inventory.own[HOTBAR] = Some(sword());
        st.inventories.players.insert(player, inventory);
    }
    st.relist_players();
    st
}

fn position() -> Position {
    Position {
        x: 1.5,
        y: 64.0,
        z: 2.5,
        yaw: 0.0,
        pitch: 0.0,
    }
}

fn sword() -> ItemStack {
    let kind = Arc::new(ItemKind::plain("minecraft:diamond_sword", 1, 1));
    ItemStack::new(&kind, 1).unwrap()
}

/// Takes the tables of world `b` out, as a part of world `a` does not hold them.
pub(crate) fn leave(st: &mut State) -> (PlayerTables, WorldTables, EntityTables) {
    let mut part = st.part(BTreeSet::from(["b".to_owned()]), 0, 2);
    st.split_tables(&mut part)
}

#[test]
fn a_player_of_another_world_is_seen_as_before_the_steps() {
    let mut st = two_worlds();
    st.note_players();
    leave(&mut st);
    assert!(!st.members.contains_key(&AWAY));
    assert_eq!(st.main_hand_of(AWAY), Some(&sword()));
    assert!(st.sneaks(AWAY));
    assert_eq!(st.position_of(AWAY), Some(position()));
}

#[test]
fn a_player_of_the_world_is_read_as_they_are() {
    let mut st = two_worlds();
    st.note_players();
    st.body(HERE).stance.sneaking = false;
    assert!(!st.sneaks(HERE));
}

#[test]
fn thorns_on_an_attacker_elsewhere_wait_for_the_step_to_end() {
    let mut st = two_worlds();
    leave(&mut st);
    let worlds = ["a".to_owned()];
    st.staged.fill(&mut st.store, worlds.iter());
    st.staged.begin(&st.store);
    let thorns = Source::environment(crate::kernel::combat::DamageKind::default());
    st.strike_back(HERE, Blow::new(AWAY, thorns, 1.0));
    let held = st.staged.take_held();
    assert!(matches!(held.as_slice(), [(world, Held::Strike(blow))]
        if world == "a" && blow.target == AWAY));
}
