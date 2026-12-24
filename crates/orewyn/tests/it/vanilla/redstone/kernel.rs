//! The same cases as `circuits.rs`, run by the kernel's block writer and tick queue with
//! `vanilla:blocks` and `vanilla:redstone`, as a running world runs them.

#![allow(clippy::unwrap_used, clippy::panic, reason = "a test")]

use std::path::Path;

use orewyn::kernel::projectiles::Flight;
use orewyn::kernel::sim::Sim;
use orewyn::model::item::{ContainerData, ContainerFormat, ItemStack};
use orewyn::storage::anvil::VanillaContainers;
use orewyn_shared::world::behaviour::ItemEdit;
use orewyn_shared::world::{BlockPos, BlockRegistry};
use serde_json::Value;

use super::circuits::{read, root, run};
use super::rig::Rig;
use super::world::Vanilla;

/// `name[key=value,...]` with the properties in order of name.
fn describe(registry: &BlockRegistry, state: u32) -> String {
    let name = registry.block_name(state).unwrap();
    let info = registry.state(state).unwrap();
    let mut props: Vec<String> = info.pairs().map(|(k, v)| format!("{k}={v}")).collect();
    props.sort();
    if props.is_empty() {
        name.to_owned()
    } else {
        format!("{name}[{}]", props.join(","))
    }
}

/// The stacks of a container as the oracle writes them.
fn slots(mut items: Vec<(u8, ItemStack)>) -> Value {
    items.sort_by_key(|i| i.0);
    items
        .iter()
        .map(|(slot, s)| format!("{slot} {} {}", s.kind.name, s.count))
        .collect::<Vec<_>>()
        .into()
}

struct Kernel<'a> {
    vanilla: &'a Vanilla,
    sim: Sim,
    /// How many carts the case has summoned.
    summoned: usize,
}

fn array(at: BlockPos) -> [i32; 3] {
    [at.x, at.y, at.z]
}

impl Rig for Kernel<'_> {
    fn parse(&self, text: &str) -> u32 {
        self.vanilla.states.parse(text).unwrap()
    }

    fn observe(&mut self, kind: &str, at: BlockPos) -> Value {
        let at = array(at);
        match kind {
            "state" => {
                let state = self.sim.state(at).unwrap();
                describe(&self.vanilla.registry, state).into()
            }
            "moving" => {
                let block = self.sim.moving(at);
                let registry = &self.vanilla.registry;
                super::circuits::moving(block, |state| describe(registry, state))
            }
            "output" => self.sim.comparator_output(at).into(),
            "slots" => slots(self.sim.contents(at).items),
            "signal" => {
                let live = &self.vanilla.live;
                live.best_neighbor_signal(&mut self.sim.level(), at).into()
            }
            "quasi" => {
                let live = &self.vanilla.live;
                live.has_quasi_signal(&mut self.sim.level(), at).into()
            }
            other => panic!("unknown watch {other}"),
        }
    }

    fn place(&mut self, at: BlockPos, state: u32) {
        self.sim.place(array(at), state);
    }

    fn set(&mut self, at: BlockPos, state: u32) {
        self.sim.set(array(at), state);
    }

    fn use_block(&mut self, at: BlockPos) {
        self.sim.use_block(array(at), 180.0);
    }

    fn shoot(&mut self, arrow: bool, from: [f64; 3], motion: [f64; 3]) {
        let flight = if arrow { Flight::arrow } else { Flight::thrown };
        self.sim.shoot(flight(from, motion));
    }

    fn entities(&mut self, at: BlockPos, count: u32) {
        if count == 0 {
            self.sim.remove_carts(array(at));
            self.sim.remove_shots(array(at));
        }
        self.sim.stand(array(at), count);
    }

    fn land(&mut self, at: BlockPos) {
        self.sim.land(array(at));
    }

    fn cart(&mut self, at: BlockPos) {
        let [x, y, z] = array(at).map(f64::from);
        let at = [x + 0.5, y + 0.0625, z + 0.5];
        assert!(self.sim.summon_cart("minecraft:minecart", at, [0.0; 3]));
    }

    fn summon(&mut self, action: &Value) {
        super::carts::summon(&mut self.sim, self.vanilla, action, self.summoned);
        self.summoned += 1;
    }

    fn cart_slots(&mut self, number: usize) -> Value {
        let data = self.sim.cart_contents(number);
        data.map_or(Value::Null, |d| slots(d.items))
    }

    fn set_day_time(&mut self, day_time: u64) {
        self.sim.set_day_time(day_time);
    }

    fn step(&mut self) {
        self.sim.tick();
    }

    fn disable(&mut self, at: BlockPos, slots: &Value) {
        let slots = slots.as_array().unwrap().iter();
        let mask = slots.fold(0, |mask, s| mask | 1 << s.as_u64().unwrap());
        self.sim.disable(array(at), mask);
    }

    fn book(&mut self, at: BlockPos, pages: u64) {
        let pages = vec![r#""page""#; usize::try_from(pages).unwrap()].join(",");
        let components = format!("{{\"minecraft:writable_book_content\":{{pages:[{pages}]}}}}");
        let kind = self.vanilla.items.get("minecraft:writable_book").unwrap();
        let mut book = ItemStack::new(kind, 1).unwrap();
        book.components = VanillaContainers
            .data_from_text(&components)
            .unwrap()
            .into();
        self.sim.put_book(array(at), book);
    }

    fn turn(&mut self, at: BlockPos, page: u64) {
        self.sim.turn_page(array(at), u16::try_from(page).unwrap());
    }

    fn fill(&mut self, at: BlockPos, items: &Value) {
        let data = contents(self.vanilla, items);
        self.sim.fill(array(at), &data);
    }
}

/// The stacks that a case states, each as slot, item, count and maybe `water` for a bottle
/// of water.
pub fn contents(vanilla: &Vanilla, items: &Value) -> ContainerData {
    let items = items.as_array().unwrap().iter();
    ContainerData {
        items: items
            .map(|item| {
                let slot = u8::try_from(item[0].as_u64().unwrap()).unwrap();
                let count = u8::try_from(item[2].as_u64().unwrap()).unwrap();
                let kind = vanilla.items.get(item[1].as_str().unwrap()).unwrap();
                let mut stack = ItemStack::new(kind, count).unwrap();
                if item[3] == "water" {
                    let water = VanillaContainers.edited(&[], &ItemEdit::WaterBottle);
                    stack.components = water.into();
                }
                (slot, stack)
            })
            .collect(),
        ..ContainerData::default()
    }
}

/// Runs every case of `root` and fails with the first difference of each.
fn matches_vanilla(root: &Path) {
    let vanilla = Vanilla::load();
    let mut paths: Vec<_> = std::fs::read_dir(root.join("cases"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    let failures: Vec<String> = paths
        .iter()
        .filter_map(|path| {
            let name = path.file_name().unwrap().to_str().unwrap();
            let case = read(path);
            let recording = read(&root.join("recordings").join(name));
            let mut rig = Kernel {
                vanilla: &vanilla,
                sim: vanilla.sim(&case),
                summoned: 0,
            };
            run(&mut rig, &case, &recording, &|_| false).map(|d| format!("{name}: {d}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_running_world_matches_vanilla_on_every_tick() {
    matches_vanilla(&root());
}

#[test]
fn arrows_press_wooden_buttons_and_hit_targets_as_in_vanilla() {
    matches_vanilla(&root().with_file_name("arrows"));
}

#[test]
fn big_dripleaves_tilt_as_in_vanilla() {
    matches_vanilla(&root().with_file_name("dripleaf"));
}

#[test]
fn items_move_between_containers_as_in_vanilla() {
    matches_vanilla(&root().with_file_name("transfer"));
}

#[test]
fn daylight_detectors_read_the_sky_as_in_vanilla() {
    matches_vanilla(&root().with_file_name("daylight"));
}

#[test]
fn lecterns_signal_their_pages_as_in_vanilla() {
    matches_vanilla(&root().with_file_name("lectern"));
}
