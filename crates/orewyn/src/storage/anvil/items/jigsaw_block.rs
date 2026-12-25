//! The block entity of a jigsaw block, under vanilla's keys.

use orewyn_shared::world::Compound;

use super::{VanillaContainers, decode, int};
use crate::model::{JigsawBlockFormat, JigsawSettings};
use crate::wire::{Encode as _, Nbt, NbtCompound};

impl JigsawBlockFormat for VanillaContainers {
    fn jigsaw_block(&self, s: &JigsawSettings) -> Vec<u8> {
        let string = |v: &str| Nbt::String(v.to_owned());
        let c = NbtCompound::default()
            .with("id", string("minecraft:jigsaw"))
            .with("name", string(&s.name))
            .with("target", string(&s.target))
            .with("pool", string(&s.pool))
            .with("final_state", string(&s.final_state))
            .with("joint", string(&s.joint))
            .with("placement_priority", Nbt::Int(s.placement_priority))
            .with("selection_priority", Nbt::Int(s.selection_priority));
        let mut out = Vec::new();
        c.encode(&mut out);
        out
    }

    fn generated_block_entity(&self, data: &Compound) -> Vec<u8> {
        crate::storage::anvil::block_entity_nbt(data)
    }

    fn read_jigsaw_block(&self, nbt: &[u8]) -> JigsawSettings {
        let c = decode(nbt);
        let default = JigsawSettings::default();
        let text = |key: &str, default: String| {
            c.get(key)
                .and_then(Nbt::as_str)
                .map_or(default, str::to_owned)
        };
        let number = |key: &str| {
            int(c.get(key))
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(0)
        };
        JigsawSettings {
            name: text("name", default.name),
            target: text("target", default.target),
            pool: text("pool", default.pool),
            final_state: text("final_state", default.final_state),
            joint: text("joint", default.joint),
            placement_priority: number("placement_priority"),
            selection_priority: number("selection_priority"),
        }
    }
}
