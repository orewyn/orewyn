//! `host:loot/tables.fill`.

use uuid::Uuid;
use wasmtime::component::{ComponentType, Lift};

use crate::kernel::{ContainerChoice, FillTarget, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;

/// The WIT record `container-loot`.
#[derive(ComponentType, Lift)]
#[component(record)]
pub(super) struct Loot {
    table: String,
    seed: i64,
    luck: f32,
}

/// The cart or boat with this UUID.
pub(super) fn entity(uuid: &str) -> Result<FillTarget, ContractError> {
    let uuid = Uuid::parse_str(uuid).map_err(|_| failed("not a UUID"))?;
    Ok(FillTarget::Entity(uuid))
}

pub(super) fn fill(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    into: FillTarget,
    loot: Option<Loot>,
    opener: Option<Handle>,
) -> Result<(), ContractError> {
    if loot.as_ref().is_some_and(|l| !l.luck.is_finite()) {
        return Err(failed("luck is finite"));
    }
    let loot = loot.map(|l| ContainerChoice {
        table: l.table,
        seed: l.seed,
        luck: l.luck,
    });
    worlds
        .fill_loot(by, world, into, loot, opener)
        .map_err(failed)
}
