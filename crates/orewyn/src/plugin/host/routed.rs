//! The provider of a contract at world or region scope: it routes a call to the copy of its handle.

use std::sync::{Arc, TryLockError};

use crate::plugin::contracts::{ContractError, DynContract, Value};

use crate::plugin::host::cell::Routes;

/// The key of a copy in [`Routes`]: the world, and for a region copy its key.
#[must_use]
pub fn route_key(world: &str, region: u64) -> String {
    if region == 0 {
        world.to_owned()
    } else {
        format!("{world}\u{1}{region}")
    }
}

/// A world-scope or region-scope plugin as the provider of one contract:
/// the call goes to the copy that its first handle belongs to.
pub struct RoutedProvider {
    /// Whether the copies are one for each region.
    pub region: bool,
    /// The copies.
    pub routes: Arc<Routes>,
    /// The worlds, to find the world of a handle.
    pub worlds: Arc<crate::kernel::Worlds>,
    /// The contract ID.
    pub contract: String,
    /// The contract version.
    pub version: String,
}

impl DynContract for RoutedProvider {
    fn at_region_scope(&self) -> bool {
        self.region
    }

    fn call(&self, function: &str, args: Vec<Value>) -> Result<Value, ContractError> {
        let cell = args
            .iter()
            .find_map(|a| match a {
                Value::Handle(h) if self.region => self
                    .worlds
                    .region_of(*h)
                    .map(|(w, r)| self.routes.get(&route_key(&w, r))),
                Value::Handle(h) => self.worlds.with_world_of(*h, |w| self.routes.get(w)),
                _ => None,
            })
            .flatten()
            .ok_or(ContractError::UnavailableInWorld)?;
        match cell.try_lock() {
            Ok(mut c) => c.contract(&self.contract, &self.version, function, &args),
            Err(TryLockError::WouldBlock) => Err(ContractError::Busy(self.contract.clone())),
            Err(TryLockError::Poisoned(_)) => Err(ContractError::Trapped("poisoned".to_owned())),
        }
    }
}
