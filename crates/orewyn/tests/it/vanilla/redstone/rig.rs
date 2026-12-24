//! What a case needs of a host that it runs on, and the in-memory one.

use orewyn::vanilla::redstone::{Host, signal::Wires};
use orewyn_shared::world::BlockPos;
use serde_json::Value;

use super::circuits::moving;
use crate::vanilla::redstone::common::World;

/// A host that a case runs on: the in-memory one here, or the kernel's in `kernel.rs`.
pub trait Rig {
    fn parse(&self, text: &str) -> u32;
    fn observe(&mut self, kind: &str, at: BlockPos) -> Value;
    fn place(&mut self, at: BlockPos, state: u32);
    fn set(&mut self, at: BlockPos, state: u32);
    fn use_block(&mut self, at: BlockPos);
    fn entities(&mut self, at: BlockPos, count: u32);
    fn cart(&mut self, at: BlockPos);
    /// Lets an entity stand on the big dripleaf leaf at `at`.
    fn land(&mut self, _at: BlockPos) {
        panic!("this host has no ground for entities");
    }
    fn step(&mut self);
    /// Sets the time of day.
    fn set_day_time(&mut self, _day_time: u64) {
        panic!("this host has no sky");
    }
    /// Summons a minecart of any kind, as the action states it.
    fn summon(&mut self, _action: &Value) {
        panic!("this host has no summoned carts");
    }
    /// What the `n`th summoned cart holds.
    fn cart_slots(&mut self, _number: usize) -> Value {
        panic!("this host holds no items");
    }
    /// Shoots an arrow or throws something else from `from` with `motion`.
    fn shoot(&mut self, _arrow: bool, _from: [f64; 3], _motion: [f64; 3]) {
        panic!("this host flies nothing");
    }
    /// Puts stacks, each as slot, item and count, into the container at `at`.
    fn fill(&mut self, _at: BlockPos, _items: &Value) {
        panic!("this host holds no items");
    }
    /// Puts a book of `pages` pages on the lectern at `at`.
    fn book(&mut self, _at: BlockPos, _pages: u64) {
        panic!("this host holds no items");
    }
    /// Opens the book of the lectern at `at` on `page`, as a button of its screen does.
    fn turn(&mut self, _at: BlockPos, _page: u64) {
        panic!("this host holds no items");
    }
    /// Disables these slots of the crafter at `at`.
    fn disable(&mut self, _at: BlockPos, _slots: &Value) {
        panic!("this host holds no items");
    }
}

impl Rig for World {
    fn parse(&self, text: &str) -> u32 {
        World::parse(self, text)
    }

    fn observe(&mut self, kind: &str, at: BlockPos) -> Value {
        match kind {
            "state" => self.describe(self.state(at)).into(),
            "output" => self.comparator_at(at).into(),
            "signal" => self
                .engine
                .best_neighbor_signal(self, at, Wires::Signal)
                .into(),
            "quasi" => self.engine.has_quasi_signal(self, at).into(),
            "moving" => moving(self.moving(at), |state| self.describe(state)),
            other => panic!("unknown watch {other}"),
        }
    }

    fn place(&mut self, at: BlockPos, state: u32) {
        World::place(self, at, state);
    }

    fn set(&mut self, at: BlockPos, state: u32) {
        World::set(self, at, state);
    }

    fn use_block(&mut self, at: BlockPos) {
        World::use_block(self, at);
    }

    fn entities(&mut self, at: BlockPos, count: u32) {
        World::entities(self, at, count);
    }

    fn cart(&mut self, at: BlockPos) {
        World::cart(self, at);
    }

    fn step(&mut self) {
        World::step(self);
    }
}
