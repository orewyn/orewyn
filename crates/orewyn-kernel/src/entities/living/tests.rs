//! Which mobs a tick of the walkers marks as changed, which the tick then publishes.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orewyn_contracts::Resolved;
use orewyn_contracts::contracts::Registry;
use orewyn_model::model::{WorldSet, edge_channel};
use uuid::Uuid;

use super::walker;
use crate::kernel::entities::Entity;
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::runner::{KernelParts, build_state};
use crate::kernel::stats::KernelStats;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::{
    CommandEnv, EventSettings, KernelConfig, PlayerSettings, SharedHandles, TemplateWorlds,
    WorldLimits, Worlds,
};

/// A kernel with no player, so that nothing keeps a mob active.
fn empty() -> State {
    let (_, events) = edge_channel(1, 1, Duration::from_secs(1));
    let handles = SharedHandles::new();
    let limits = WorldLimits {
        max_worlds: 1,
        entities: 0,
    };
    let parts = KernelParts {
        events,
        slots: Vec::new(),
        graph: Resolved::default(),
        registry: Arc::new(Registry::new(Arc::new(handles.clone()))),
        worlds: Arc::new(Worlds::new(handles.clone(), "world".to_owned(), limits)),
        handles,
        world_set: WorldSet::default(),
        chunk_worlds: BTreeMap::new(),
        templates: TemplateWorlds::default(),
        players: PlayerSettings::default(),
        config: KernelConfig::default(),
        events_settings: EventSettings::default(),
        recording: None,
        commands: CommandEnv::default(),
        reload: None,
    };
    build_state(parts, &Arc::new(KernelStats::default()))
}

fn add_zombie(st: &mut State, id: u64, no_ai: bool, velocity: [f64; 3]) {
    let kind = EntityKind::by_name("zombie").unwrap();
    let mut e = Entity::new(
        "world".to_owned(),
        Uuid::from_u128(id.into()),
        kind,
        [0.5; 3],
    );
    e.living = walker("zombie", e.position).map(Box::new);
    (e.no_ai, e.velocity) = (no_ai, velocity);
    st.entities.all.insert(EntityId(id), e);
}

#[test]
fn a_tick_marks_only_the_mob_whose_velocity_it_clears() {
    let mut st = empty();
    add_zombie(&mut st, 1, false, [0.0; 3]);
    // One that no player keeps active keeps what pushed it.
    add_zombie(&mut st, 2, false, [0.1, 0.0, 0.0]);
    add_zombie(&mut st, 3, true, [0.0; 3]);
    add_zombie(&mut st, 4, true, [0.1, 0.0, 0.0]);
    st.entities.all.take_changed();
    st.tick_living();
    assert_eq!(st.entities.all.take_changed(), [EntityId(4)]);
    let velocity = |id| st.entities.all.get(&EntityId(id)).unwrap().velocity;
    assert_eq!(
        velocity(2).map(f64::to_bits),
        [0.1, 0.0, 0.0].map(f64::to_bits)
    );
    assert_eq!(
        velocity(4).map(f64::to_bits),
        [0.0_f64; 3].map(f64::to_bits)
    );
}
