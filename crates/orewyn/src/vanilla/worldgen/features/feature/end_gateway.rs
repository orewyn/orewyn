//! `end_gateway`: the gateway block in its bedrock frame.

use orewyn_shared::world::Tag;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;

/// `EndGatewayConfiguration`.
pub struct EndGateway {
    /// Where the gateway leads, when the config says so.
    exit: Option<Vec<i32>>,
    exact: bool,
}

impl EndGateway {
    pub(super) fn parse(v: &Value) -> Result<Self, DataError> {
        let exit = v.get("exit").map(|exit| {
            let axes = exit.as_array().into_iter().flatten();
            let axes = axes.filter_map(|a| i32::try_from(a.as_i64()?).ok());
            axes.collect::<Vec<_>>()
        });
        if exit.as_ref().is_some_and(|e| e.len() != 3) {
            return Err(DataError::invalid("end_gateway exit"));
        }
        let exact = v["exact"].as_bool().unwrap_or(false);
        Ok(Self { exit, exact })
    }
}

impl EndGateway {
    /// `EndGatewayFeature.place`.
    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        if !frame(ctx, origin) {
            return false;
        }
        let [x, y, z] = origin;
        if let (Some(exit), Some(entity)) = (&self.exit, ctx.region.block_entity_mut(x, y, z)) {
            entity.insert("exit_portal".into(), Tag::IntArray(exit.clone()));
            if self.exact {
                entity.insert("ExactTeleport".into(), Tag::Byte(1));
            }
        }
        true
    }
}

/// The gateway block in its bedrock frame.
fn frame(ctx: &mut Ctx, origin: [i32; 3]) -> bool {
    let registry = &ctx.region.shared.registry;
    let (Some(air), Some(bedrock), Some(gateway)) = (
        registry.default_state("minecraft:air"),
        registry.default_state("minecraft:bedrock"),
        registry.default_state("minecraft:end_gateway"),
    ) else {
        return false;
    };
    let [x, y, z] = origin;
    for dz in -1..=1 {
        for dy in -2..=2i32 {
            for dx in -1..=1 {
                let end = dy.abs() == 2;
                let state = if (dx, dy, dz) == (0, 0, 0) {
                    gateway
                } else if dy != 0 && (dx == 0 || dz == 0) && (!end || (dx == 0 && dz == 0)) {
                    bedrock
                } else {
                    air
                };
                ctx.region.set(x + dx, y + dy, z + dz, state);
            }
        }
    }
    true
}
