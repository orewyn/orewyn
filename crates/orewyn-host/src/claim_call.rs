//! The call of `orewyn:block/behaviour`: the level of one world goes into the store of the
//! copy and comes back after the call, whatever the call did.

mod build;
mod strike;

use orewyn_shared::world::behaviour::Held;
use wasmtime::component::{ComponentNamedList, Lift, Lower};

use crate::kernel::{ClickAt, Footstep, HeldCall, Lent, PluginFault};

use crate::plugin::BlockHook;
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::cell::Cell;
use crate::plugin::host::convert::client::footstep::{WitHeld, WitStep};
use crate::plugin::host::copy::Copy;
use crate::plugin::host::deadline::arm;
use crate::plugin::host::host_level::WitWorld;
use crate::plugin::host::item_cost::WitCost;

/// The interface that a plugin with claims exports.
pub(crate) const BEHAVIOUR: &str = "orewyn:block/behaviour";

/// Its version.
pub(crate) const BEHAVIOUR_VERSION: &str = "0.1.0";

/// The interface that a plugin with a station claim exports.
pub(crate) const STATION: &str = "orewyn:block/station";

/// Its version.
pub(crate) const STATION_VERSION: &str = "0.1.0";

const BEHAVIOURS: (&str, &str) = (BEHAVIOUR, BEHAVIOUR_VERSION);

type Batch<'a> = (WitWorld, u64, &'a [u64]);
type Steps<'a> = (WitWorld, u64, &'a [WitStep]);

type Done = (Result<(), String>,);
type Use<'a> = (
    WitWorld,
    u64,
    u64,
    WitWorld,
    u8,
    (f32, f32, f32),
    bool,
    &'a str,
);
type Taken = (Result<bool, String>,);
type Dispense<'a> = (WitWorld, u64, u64, u8, &'a str);
type Cost = (Result<Option<WitCost>, String>,);
type Holds<'a> = (WitWorld, u64, &'a [WitHeld]);
type HeldTicks = (Result<u32, String>,);
type Wear = (Result<Vec<u32>, String>,);
type Meal = (WitWorld, u64, u64);

impl Copy {
    /// Calls the function `name`; the level is in the store while the call runs.
    pub(super) fn with_level<P, R>(
        &mut self,
        level: &Lent,
        (interface, version): (&str, &str),
        name: &str,
        params: impl FnOnce(WitWorld) -> P,
    ) -> Result<R, PluginFault>
    where
        P: ComponentNamedList + Lower,
        R: ComponentNamedList + Lift + 'static,
    {
        let world = level
            .with(|l| Ok(WitWorld::from(l.world())))
            .map_err(PluginFault::Failed)?;
        self.store.data_mut().level = Some(level.clone());
        let result = self.call_behaviour((interface, version), name, params(world));
        self.store.data_mut().level = None;
        result
    }

    fn call_behaviour<P, R>(
        &mut self,
        (interface, version): (&str, &str),
        name: &str,
        params: P,
    ) -> Result<R, PluginFault>
    where
        P: ComponentNamedList + Lower,
        R: ComponentNamedList + Lift + 'static,
    {
        let export = self
            .export(interface, version, name)
            .map_err(|e: ContractError| PluginFault::Failed(e.to_string()))?;
        let typed = export
            .func
            .typed::<P, R>(&self.store)
            .map_err(|e| PluginFault::Failed(format!("{e:#}")))?;
        let _running = arm(&mut self.store, &self.shared);
        typed
            .call(&mut self.store, params)
            .map_err(|e| PluginFault::Trap(format!("{e:#}")))
    }
}

impl Cell {
    pub(super) fn claim_call<T>(
        &mut self,
        call: impl FnOnce(&mut Copy) -> Result<Result<T, String>, PluginFault>,
    ) -> Result<T, PluginFault> {
        let Some(copy) = self.called() else {
            return Err(PluginFault::Trap("no live copy".to_owned()));
        };
        let result = call(copy).and_then(|r| r.map_err(PluginFault::Failed));
        if let Err(PluginFault::Trap(why)) = &result {
            let why = why.clone();
            self.renew(&why);
        }
        result
    }

    /// Calls the function of a hook with its starts.
    pub(crate) fn block_hook(
        &mut self,
        level: &Lent,
        hook: BlockHook,
        seed: u64,
        starts: &[u64],
    ) -> Result<(), PluginFault> {
        self.claim_call(|copy| {
            let params = |world| -> Batch<'_> { (world, seed, starts) };
            copy.with_level::<_, Done>(level, BEHAVIOURS, hook.export(), params)
                .map(|(r,)| r)
        })
    }

    /// Calls `bone-meal` or `grow-tree`; whether the block took it.
    pub(crate) fn grow(
        &mut self,
        level: &Lent,
        hook: BlockHook,
        seed: u64,
        at: u64,
    ) -> Result<bool, PluginFault> {
        self.claim_call(|copy| {
            let params = |world| -> Meal { (world, seed, at) };
            let name = hook.export();
            copy.with_level::<_, Taken>(level, BEHAVIOURS, name, params)
                .map(|(r,)| r)
        })
    }

    /// Calls `step-ons` or `fall-ons`.
    pub(crate) fn block_steps(
        &mut self,
        level: &Lent,
        hook: BlockHook,
        seed: u64,
        steps: &[Footstep],
    ) -> Result<(), PluginFault> {
        let steps: Vec<WitStep> = steps.iter().map(WitStep::from).collect();
        self.claim_call(|copy| {
            let params = |world| -> Steps<'_> { (world, seed, &steps) };
            copy.with_level::<_, Done>(level, BEHAVIOURS, hook.export(), params)
                .map(|(r,)| r)
        })
    }

    /// Calls `use-block`; what the use costs, if the plugin took it.
    pub(crate) fn block_use(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        player: Handle,
        click: ClickAt,
        item: &str,
    ) -> Result<Option<Held>, PluginFault> {
        self.claim_call(|copy| {
            let ClickAt {
                face,
                cursor: [x, y, z],
                off_hand,
            } = click;
            let player = player.into();
            let params =
                |world| -> Use<'_> { (world, seed, at, player, face, (x, y, z), off_hand, item) };
            copy.with_level::<_, Cost>(level, BEHAVIOURS, BlockHook::Use.export(), params)
                .map(|(r,)| r.map(|cost| cost.map(Held::from)))
        })
    }

    /// Calls `dispense`; what the dispenser pays, if the plugin used the item.
    pub(crate) fn block_dispense(
        &mut self,
        level: &Lent,
        seed: u64,
        at: u64,
        facing: u8,
        item: &str,
    ) -> Result<Option<Held>, PluginFault> {
        self.claim_call(|copy| {
            let params = |world| -> Dispense<'_> { (world, seed, at, facing, item) };
            let export = BlockHook::Dispense.export();
            copy.with_level::<_, Cost>(level, BEHAVIOURS, export, params)
                .map(|(r,)| r.map(|cost| cost.map(Held::from)))
        })
    }

    /// Calls `hold-use`: the ticks that the plugin holds the item for.
    pub(crate) fn hold_use(
        &mut self,
        level: &Lent,
        seed: u64,
        used: &HeldCall,
    ) -> Result<u32, PluginFault> {
        self.claim_call(|copy| {
            let (at, face, off_hand) = (used.at, used.face, used.off_hand);
            let [x, y, z] = used.cursor;
            let player = used.player.into();
            let item = used.item.as_str();
            let params =
                |world| -> Use<'_> { (world, seed, at, player, face, (x, y, z), off_hand, item) };
            copy.with_level::<_, HeldTicks>(level, BEHAVIOURS, BlockHook::HeldUse.export(), params)
                .map(|(r,)| r)
        })
    }

    /// Calls `held-steps`: the durability that each item loses.
    pub(crate) fn held_steps(
        &mut self,
        level: &Lent,
        seed: u64,
        uses: &[HeldCall],
    ) -> Result<Vec<u32>, PluginFault> {
        let uses: Vec<WitHeld> = uses.iter().map(WitHeld::from).collect();
        self.claim_call(|copy| {
            let params = |world| -> Holds<'_> { (world, seed, &uses) };
            copy.with_level::<_, Wear>(level, BEHAVIOURS, "held-steps", params)
                .map(|(r,)| r)
        })
    }

    /// Calls `held-ends`.
    pub(crate) fn held_ends(
        &mut self,
        level: &Lent,
        seed: u64,
        uses: &[HeldCall],
    ) -> Result<(), PluginFault> {
        let uses: Vec<WitHeld> = uses.iter().map(WitHeld::from).collect();
        self.claim_call(|copy| {
            let params = |world| -> Holds<'_> { (world, seed, &uses) };
            copy.with_level::<_, Done>(level, BEHAVIOURS, "held-ends", params)
                .map(|(r,)| r)
        })
    }
}
