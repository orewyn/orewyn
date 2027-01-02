//! The calls of `host:entities/any` that take or give floats.

use uuid::Uuid;

use crate::kernel::{Act, LeashAct, Origin};
use crate::plugin::contracts::{ContractError, Handle};
use crate::plugin::host::host_api::failed;
use crate::plugin::host::host_entities::any;
use crate::plugin::host::host_npcs::pose;
use crate::plugin::host::host_players;

use super::attributes::ModifierRow;
use super::{Call, Id, Import, handle};

/// `host:entities/any`.
pub(super) fn any(import: Import<'_, '_>) -> Option<wasmtime::Result<()>> {
    type Teleport = (String, Id, f64, f64, f64, f32, f32);
    Some(match import.function {
        "teleport" => import.answer(|call, (uuid, w, x, y, z, yaw, pitch): Teleport| {
            let (position, rotation) = pose([x, y, z], [yaw, pitch])?;
            let place = Act::Place {
                world: None,
                position,
                rotation,
            };
            act(call, &uuid, Some(handle(w)), place)
        }),
        "turn" => import.answer(|call, (uuid, yaw, pitch): (String, f32, f32)| {
            let (_, rotation) = pose([0.0; 3], [yaw, pitch])?;
            act(call, &uuid, None, Act::Turn(rotation))
        }),
        "damage" => import.answer(|call, (uuid, kind, amount): (String, String, f32)| {
            let hurt = Act::Body(host_players::damage(&kind, amount)?);
            act(call, &uuid, None, hurt)
        }),
        "damage-at" => import.answer(
            |call, (uuid, kind, amount, x, y, z): (String, String, f32, f64, f64, f64)| {
                let (from, _) = pose([x, y, z], [0.0; 2])?;
                strike(call, &uuid, &kind, amount, Origin::At(from))
            },
        ),
        "damage-by" => import.answer(
            |call, (uuid, kind, amount, direct, cause): (String, String, f32, String, String)| {
                let (by, cause) = (any::uuid(&direct)?, any::uuid(&cause)?);
                strike(call, &uuid, &kind, amount, Origin::By { by, cause })
            },
        ),
        "push" => import.answer(|call, (uuid, x, y, z): (String, f64, f64, f64)| {
            let push = Act::Body(host_players::set_velocity([x, y, z])?);
            act(call, &uuid, None, push)
        }),
        "set-leash-lengths" => import.answer(
            |call, (uuid, holder, snap, elastic): (String, String, f32, f32)| {
                let asked = lengths(any::uuid(&holder)?, snap, elastic)?;
                act(call, &uuid, None, Act::Leash(asked))
            },
        ),
        "set-attribute" => import.answer(|call, (uuid, name, value): (String, String, f64)| {
            let set = Act::Body(host_players::set_attribute(&name, value)?);
            act(call, &uuid, None, set)
        }),
        "eye-height" => import.answer(|call, (uuid,): (String,)| {
            let uuid = any::uuid(&uuid)?;
            call.by().0.eye_height(uuid).map_err(failed)
        }),
        "attribute" => import.answer(|call, (uuid, name): (String, String)| {
            let a = host_players::attribute(&name)?;
            let (worlds, _) = call.by();
            let base = any::attributes(worlds, &uuid)?.base(a);
            base.ok_or_else(|| failed(format!("the base `{}` of this mob is not known", a.name)))
        }),
        "attribute-value" => import.answer(|call, (uuid, name): (String, String)| {
            let a = host_players::attribute(&name)?;
            let (worlds, _) = call.by();
            let value = any::attributes(worlds, &uuid)?.value(a);
            value.ok_or_else(|| failed(format!("the base `{}` of this mob is not known", a.name)))
        }),
        "attribute-modifiers" => import.answer(|call, (uuid, name): (String, String)| {
            let a = host_players::attribute(&name)?;
            let (worlds, _) = call.by();
            let all = any::attributes(worlds, &uuid)?;
            let all = all.modifiers.of(a.name).iter().map(ModifierRow::from);
            Ok(all.collect::<Vec<_>>())
        }),
        "add-attribute-modifier" => {
            import.answer(|call, (uuid, name, m): (String, String, ModifierRow)| {
                act(call, &uuid, None, Act::Body(m.added_to(&name)?))
            })
        }
        _ => return None,
    })
}

fn strike(
    call: &Call<'_>,
    uuid: &str,
    kind: &str,
    amount: f32,
    origin: Origin,
) -> Result<(), ContractError> {
    let (kind, amount) = host_players::hurt(kind, amount)?;
    let strike = Act::Strike {
        kind,
        amount,
        origin,
    };
    act(call, uuid, None, strike)
}

fn act(call: &Call<'_>, uuid: &str, to: Option<Handle>, act: Act) -> Result<(), ContractError> {
    let (worlds, by) = call.by();
    any::ask(worlds, &by, uuid, to, act)
}

/// The longest leash that a plugin can ask for, in blocks.
const LONGEST_LEASH: f32 = 64.0;

/// The lengths of `set-leash-lengths`; an `elastic` of 0 never pulls.
fn lengths(holder: Uuid, snap: f32, elastic: f32) -> Result<LeashAct, ContractError> {
    let snaps = snap > 0.0 && snap <= LONGEST_LEASH;
    if !snaps || !(0.0..=snap).contains(&elastic) {
        return Err(failed(
            "a leash breaks above 0 and at most at 64 blocks, and pulls at 0 to that length",
        ));
    }
    Ok(LeashAct::Lengths {
        holder,
        snap: snap.into(),
        elastic: (elastic > 0.0).then_some(elastic.into()),
    })
}
