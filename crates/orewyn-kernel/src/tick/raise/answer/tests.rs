use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use orewyn_contracts::contracts::{HandleCheck, Registry};
use orewyn_contracts::{BlockHook, ContractCatalog, Manifest, resolve};
use uuid::Uuid;

use crate::TrapSignal;
use crate::kernel::chunks::ChunkWorld;
use crate::kernel::chunks::tests::mock::{Memory, Test};
use crate::kernel::chunks::tests::{providers, settings};
use crate::kernel::entities::{Entity, SPAWNED};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::portals::Links;
use crate::kernel::runner::build_state;
use crate::kernel::slot::port::Ask;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::{
    CommandEnv, EventSettings, KernelConfig, KernelParts, KernelStats, PlayerSettings, PluginFault,
    PluginInstance, PluginSlot, SharedHandles, TemplateWorlds, TickInput, TickOutput, WorldLimits,
    Worlds,
};
use crate::model::{WorldSet, edge_channel};

struct Idle;

impl PluginInstance for Idle {
    fn tick(&mut self, _: TickInput) -> Result<TickOutput, PluginFault> {
        Ok(TickOutput::default())
    }

    fn take_traps(&mut self) -> u32 {
        0
    }

    fn report_traps(&mut self, _: &TrapSignal) {}
}

struct NoContracts;

impl ContractCatalog for NoContracts {
    fn exclusive(&self, _: &str) -> Option<bool> {
        Some(true)
    }
}

/// A state with the world `a` and one plugin, whose manifest ends with `body`.
fn state(body: &str) -> State {
    let text = format!("id = \"test:answer\"\nversion = \"1.0.0\"\n{body}");
    let manifest = Manifest::parse(&text).unwrap();
    let graph = resolve(
        std::slice::from_ref(&manifest),
        &BTreeMap::new(),
        &NoContracts,
    )
    .unwrap();
    let handles = SharedHandles::new();
    let check: Arc<dyn HandleCheck> = Arc::new(handles.clone());
    let limits = WorldLimits {
        max_worlds: 1,
        entities: 8,
    };
    let (generator, memory) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let world = ChunkWorld {
        providers: providers(&generator, &memory),
        seed: 7,
        structures: false,
        preset: orewyn_shared::world::Preset::Normal,
        settings: settings(),
        portals: Links::default(),
    };
    let parts = KernelParts {
        commands: CommandEnv::default(),
        events: edge_channel(16, 16, Duration::from_secs(1)).1,
        slots: vec![PluginSlot::new(manifest, Box::new(Idle))],
        worlds: Arc::new(Worlds::new(handles.clone(), "a".to_owned(), limits)),
        world_set: WorldSet::default(),
        templates: TemplateWorlds::default(),
        chunk_worlds: BTreeMap::from([("a".to_owned(), world)]),
        players: PlayerSettings::default(),
        graph,
        registry: Arc::new(Registry::new(check)),
        handles,
        config: KernelConfig::default(),
        events_settings: EventSettings::default(),
        recording: None,
        reload: None,
    };
    build_state(parts, &Arc::new(KernelStats::default()))
}

fn spawn_a_mob(st: &mut State) {
    let kind = EntityKind::by_name("zombie").unwrap();
    let mob = Entity::new("a".to_owned(), Uuid::nil(), kind, [0.5, 64.0, 0.5]);
    st.entities.add(EntityId(1), mob);
    st.raise_entity(SPAWNED, EntityId(1));
}

#[test]
fn a_mob_that_spawns_unheard_asks_for_no_plugin() {
    let mut st = state("");
    spawn_a_mob(&mut st);
    assert!(!st.plugins_must_act());
    assert!(st.pending_events.is_empty());
}

#[test]
fn a_mob_that_spawns_heard_asks_for_its_plugin() {
    let mut st = state("[events.\"orewyn:world/entity-spawned\"]\n");
    spawn_a_mob(&mut st);
    assert!(st.plugins_must_act());
}

#[test]
fn a_hook_of_a_claimed_block_asks_for_its_plugin() {
    let mut st = state(
        "[permissions]\nrequest = [\"host:blocks/behaviour\"]\n\
         [blocks]\n\"minecraft:wheat\" = [\"random-tick\"]\n",
    );
    assert!(!st.plugins_must_act());
    let ask = Ask::Hook {
        hook: BlockHook::RandomTick,
        starts: Vec::new(),
    };
    st.lend("a", 1, ask);
    assert!(st.plugins_must_act());
}

#[test]
fn what_a_player_did_asks_for_the_plugin_that_hears_it() {
    let mut st = state("[events.\"orewyn:player/picked-up\"]\n");
    st.members.insert(EntityId(1), "a".to_owned());
    st.picked_up(EntityId(1), "minecraft:stick", 1);
    assert!(st.plugins_must_act());
}
