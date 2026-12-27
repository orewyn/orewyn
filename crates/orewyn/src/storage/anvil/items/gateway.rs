//! The data of an end gateway's block entity, as vanilla reads and writes it.

use super::{VanillaContainers, decode, int};
use crate::model::item::{GatewayData, GatewayFormat};
use crate::wire::{Encode, Nbt};

const AGE: &str = "Age";

/// The bounds of vanilla's `isInSpawnableBounds`.
const WIDTH: i32 = 30_000_000;
const HEIGHT: i32 = 20_000_000;

impl GatewayFormat for VanillaContainers {
    fn gateway(&self, nbt: &[u8]) -> GatewayData {
        let c = decode(nbt);
        // Vanilla's codec takes a list too, which is what a command writes.
        let exit = match c.get("exit_portal") {
            Some(Nbt::IntArray(v)) => <[i32; 3]>::try_from(v.as_slice()).ok(),
            Some(Nbt::List(list)) => {
                let v: Option<Vec<i32>> = list
                    .items()
                    .iter()
                    .map(|v| int(Some(v)).and_then(|v| i32::try_from(v).ok()))
                    .collect();
                v.and_then(|v| <[i32; 3]>::try_from(v).ok())
            }
            _ => None,
        };
        GatewayData {
            age: int(c.get(AGE)).unwrap_or(0),
            exit: exit.filter(|[x, y, z]| {
                [x, z]
                    .iter()
                    .all(|v| v.unsigned_abs() < WIDTH.unsigned_abs())
                    && y.unsigned_abs() < HEIGHT.unsigned_abs()
            }),
            exact: int(c.get("ExactTeleport")).is_some_and(|v| v != 0),
        }
    }

    fn with_age(&self, nbt: &[u8], age: i64) -> Vec<u8> {
        let mut c = decode(nbt);
        c.insert(AGE, Nbt::Long(age));
        let mut out = Vec::new();
        c.encode(&mut out);
        out
    }
}
