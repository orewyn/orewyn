//! A plugin that changes scope in a reload: the saved state goes to the copy
//! that owns each key, and an instance entry that no world copy can take
//! refuses the set ([ADR 0078](../../../../docs/adr/0078-routing-state-on-a-scope-change.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use std::sync::{Arc, Mutex, mpsc};

use common::{manifest, parts_full, plugin};
use orewyn::kernel::reload::{Change, ReloadPlan, ReloadRequest, StateEntry, StateKey};
use orewyn::kernel::replay::{ReloadRecord, Stepper};
use orewyn::kernel::{
    CopyFactory, EventSettings, PluginFault, PluginInstance, ScopeContext, TickInput, TickOutput,
    WorldPlugin,
};
use orewyn::model::{WorldInfo, WorldSet};
use orewyn::plugin::WorldSelect;

type Log = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// A copy that saves the entries it is given and logs what it restores.
struct Copy {
    world: String,
    save: Vec<StateEntry>,
    log: Log,
}

impl PluginInstance for Copy {
    fn tick(&mut self, _: &TickInput) -> Result<TickOutput, PluginFault> {
        Ok(TickOutput::default())
    }

    fn take_traps(&mut self) -> u32 {
        0
    }

    fn save_state(&mut self) -> Result<Option<Vec<StateEntry>>, PluginFault> {
        Ok(Some(self.save.clone()))
    }

    fn restore_state(&mut self, _from: &str, entries: Vec<StateEntry>) -> Result<(), String> {
        for e in entries {
            self.log.lock().unwrap().push((self.world.clone(), e.bytes));
        }
        Ok(())
    }
}

struct Maker(Log);

impl CopyFactory for Maker {
    fn start(&self, c: &ScopeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(Box::new(Copy {
            world: c.world.clone(),
            save: vec![StateEntry {
                key: StateKey::World(c.world.clone()),
                bytes: c.world.as_bytes().to_vec(),
            }],
            log: Arc::clone(&self.0),
        }))
    }
}

fn worlds() -> WorldSet {
    let w = |id: &str| WorldInfo {
        id: id.to_owned(),
        spawn: (0.5, 64.0, 0.5),
    };
    WorldSet {
        hardcore: std::collections::BTreeSet::new(),
        default: "t:lobby".to_owned(),
        max: 8,
        worlds: vec![w("t:arena"), w("t:lobby")],
    }
}

fn entry(key: StateKey, byte: u8) -> StateEntry {
    StateEntry {
        key,
        bytes: vec![byte],
    }
}

fn plan(change: Change, graph: orewyn::plugin::Resolved) -> ReloadPlan {
    ReloadPlan {
        graph,
        changes: vec![change],
        events: EventSettings::default(),
        record: ReloadRecord::default(),
        commit: Box::new(|| {}),
        rollback: Box::new(|| {}),
    }
}

fn send(tx: &mpsc::Sender<ReloadRequest>, plan: ReloadPlan) -> mpsc::Receiver<Result<(), String>> {
    let (reply, answer) = mpsc::channel();
    tx.send(ReloadRequest { plan, reply }).unwrap();
    answer
}

fn world_plugin(log: &Log) -> WorldPlugin {
    WorldPlugin::new(
        manifest("t:s", ""),
        WorldSelect::Patterns(vec!["t:*".to_owned()]),
        Box::new(Maker(Arc::clone(log))),
    )
}

/// An instance copy that saves `save` and logs its restores under "instance".
fn instance(save: Vec<StateEntry>, log: &Log) -> orewyn::kernel::PluginSlot {
    let copy = Copy {
        world: "instance".to_owned(),
        save,
        log: Arc::clone(log),
    };
    let (mut slot, _) = plugin(manifest("t:s", ""), |_| Ok(TickOutput::default()));
    slot.instance = Box::new(copy);
    slot
}

fn stepper(
    slot: Option<orewyn::kernel::PluginSlot>,
    wp: Option<WorldPlugin>,
) -> (
    Stepper,
    mpsc::Sender<ReloadRequest>,
    orewyn::plugin::Resolved,
) {
    let (mut parts, _link) = parts_full(
        slot.into_iter().collect(),
        wp.into_iter().collect(),
        worlds(),
        3,
        EventSettings::default(),
    );
    let (tx, rx) = mpsc::channel();
    parts.reload = Some(rx);
    let graph = parts.graph.clone();
    (Stepper::new(parts, false), tx, graph)
}

#[test]
fn instance_state_goes_to_the_world_copy_that_owns_each_key() {
    let log: Log = Arc::default();
    let saved = vec![
        entry(StateKey::World("t:lobby".into()), 1),
        entry(StateKey::World("t:arena".into()), 2),
    ];
    let (mut s, tx, graph) = stepper(Some(instance(saved, &log)), None);
    s.step();
    let change = Change::Rescope {
        id: "t:s".parse().unwrap(),
        slot: None,
        world: Some(world_plugin(&log)),
    };
    let answer = send(&tx, plan(change, graph));
    s.step();
    assert_eq!(answer.recv().unwrap(), Ok(()));
    let mut got = log.lock().unwrap().clone();
    got.sort();
    assert_eq!(
        got,
        vec![
            ("t:arena".to_owned(), vec![2]),
            ("t:lobby".to_owned(), vec![1])
        ]
    );
}

#[test]
fn world_state_goes_to_the_new_instance_copy_and_each_entry_arrives_once() {
    let log: Log = Arc::default();
    let (mut s, tx, graph) = stepper(None, Some(world_plugin(&log)));
    s.step();
    let change = Change::Rescope {
        id: "t:s".parse().unwrap(),
        slot: Some(instance(Vec::new(), &log)),
        world: None,
    };
    let answer = send(&tx, plan(change, graph));
    s.step();
    assert_eq!(answer.recv().unwrap(), Ok(()));
    let mut got = log.lock().unwrap().clone();
    got.sort();
    assert_eq!(
        got,
        vec![
            ("instance".to_owned(), b"t:arena".to_vec()),
            ("instance".to_owned(), b"t:lobby".to_vec()),
        ]
    );
}

#[test]
fn an_instance_entry_that_no_world_copy_can_take_refuses_the_set() {
    let log: Log = Arc::default();
    let saved = vec![entry(StateKey::Instance, 9)];
    let (mut s, tx, graph) = stepper(Some(instance(saved, &log)), None);
    s.step();
    let change = Change::Rescope {
        id: "t:s".parse().unwrap(),
        slot: None,
        world: Some(world_plugin(&log)),
    };
    let answer = send(&tx, plan(change, graph));
    s.step();
    let why = answer.recv().unwrap().unwrap_err();
    assert!(why.contains("state entries of the instance"), "{why}");
    assert!(log.lock().unwrap().is_empty(), "nothing was restored");
}
