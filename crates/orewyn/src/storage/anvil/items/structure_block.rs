//! The block entity of a structure block, under vanilla's keys.

use orewyn_shared::world::behaviour::{StructureMirror, StructureRotation};

use super::{VanillaContainers, decode, int};
use orewyn_shared::world::BlockRegistry;

use crate::model::{
    SchematicEntity, StructureBlockFormat, StructureEntity, StructureMode, StructureSettings,
    StructureThing,
};
use crate::storage::anvil::convert::{structure_compound, structure_entity};
use crate::wire::{Encode as _, Nbt, NbtCompound, encode_to_vec};

mod schematic_entity;

/// The names of `Mirror.LEGACY_CODEC`, in the order of the values.
const MIRRORS: [&str; 3] = ["NONE", "LEFT_RIGHT", "FRONT_BACK"];
/// The names of `Rotation.LEGACY_CODEC`.
const ROTATIONS: [&str; 4] = [
    "NONE",
    "CLOCKWISE_90",
    "CLOCKWISE_180",
    "COUNTERCLOCKWISE_90",
];
/// The names of `StructureMode.LEGACY_CODEC`.
const MODES: [&str; 4] = ["SAVE", "LOAD", "CORNER", "DATA"];
/// The longest text of a data block.
const MAX_TEXT: usize = 128;

fn index(c: &NbtCompound, key: &str, names: &[&str]) -> Option<usize> {
    let name = c.get(key)?.as_str()?;
    names.iter().position(|n| *n == name)
}

impl StructureBlockFormat for VanillaContainers {
    fn read_entity(&self, mut nbt: &[u8], blocks: &BlockRegistry) -> Option<StructureThing> {
        structure_entity(NbtCompound::decode_stored(&mut nbt).ok()?, blocks)
    }

    fn write_entity(&self, thing: &StructureThing, blocks: &BlockRegistry) -> Option<Vec<u8>> {
        structure_compound(thing, blocks).map(|c| encode_to_vec(&c))
    }

    fn schematic_entity(
        &self,
        entity: &SchematicEntity,
        mark: Option<&str>,
    ) -> Option<(StructureEntity, usize)> {
        schematic_entity::read(entity, mark)
    }

    fn marked(&self, nbt: &[u8], mark: &str) -> bool {
        schematic_entity::marked(nbt, mark)
    }

    fn structure_block(&self, s: &StructureSettings) -> Vec<u8> {
        let string = |v: &str| Nbt::String(v.to_owned());
        let flag = |v: bool| Nbt::Byte(v.into());
        let mut c = NbtCompound::default()
            .with("id", string("minecraft:structure_block"))
            .with("name", string(&s.name))
            .with("author", string(&s.author))
            .with("metadata", string(&s.metadata))
            .with("rotation", string(ROTATIONS[s.rotation as usize]))
            .with("mirror", string(MIRRORS[s.mirror as usize]))
            .with("mode", string(MODES[s.mode as usize]))
            .with("ignoreEntities", flag(s.ignore_entities))
            .with("strict", flag(s.strict))
            .with("powered", flag(s.powered))
            .with("showair", flag(s.show_air))
            .with("showboundingbox", flag(s.show_bounding_box))
            .with("integrity", Nbt::Float(s.integrity))
            .with("seed", Nbt::Long(s.seed));
        for (i, axis) in ["X", "Y", "Z"].iter().enumerate() {
            c.insert(format!("pos{axis}"), Nbt::Int(s.offset[i]));
            c.insert(format!("size{axis}"), Nbt::Int(s.size[i]));
        }
        let mut out = Vec::new();
        c.encode(&mut out);
        out
    }

    fn read_structure_block(&self, nbt: &[u8]) -> StructureSettings {
        let c = decode(nbt);
        let default = StructureSettings::default();
        let text = |key: &str| {
            let value = c.get(key).and_then(Nbt::as_str).unwrap_or_default();
            value.chars().take(MAX_TEXT).collect::<String>()
        };
        let number = |key: &str| int(c.get(key)).and_then(|v| i32::try_from(v).ok());
        let flag = |key: &str, default: bool| number(key).map_or(default, |v| v != 0);
        let triple = |prefix: &str, low: i32, default: [i32; 3]| {
            [(0, "X"), (1, "Y"), (2, "Z")].map(|(i, axis)| {
                let value = number(&format!("{prefix}{axis}")).unwrap_or(default[i]);
                value.clamp(low, crate::model::MAX_STRUCTURE_SIDE)
            })
        };
        StructureSettings {
            mode: index(&c, "mode", &MODES).map_or(default.mode, |i| StructureMode::ALL[i]),
            name: c
                .get("name")
                .and_then(Nbt::as_str)
                .unwrap_or_default()
                .to_owned(),
            author: text("author"),
            metadata: text("metadata"),
            offset: triple("pos", -crate::model::MAX_STRUCTURE_SIDE, default.offset),
            size: triple("size", 0, default.size),
            mirror: index(&c, "mirror", &MIRRORS)
                .map_or(default.mirror, |i| StructureMirror::ALL[i]),
            rotation: index(&c, "rotation", &ROTATIONS)
                .map_or(default.rotation, |i| StructureRotation::ALL[i]),
            integrity: match c.get("integrity") {
                Some(Nbt::Float(v)) => v.clamp(0.0, 1.0),
                _ => default.integrity,
            },
            seed: match c.get("seed") {
                Some(Nbt::Long(v)) => *v,
                _ => default.seed,
            },
            ignore_entities: flag("ignoreEntities", default.ignore_entities),
            strict: flag("strict", default.strict),
            powered: flag("powered", default.powered),
            show_air: flag("showair", default.show_air),
            show_bounding_box: flag("showboundingbox", default.show_bounding_box),
        }
    }
}
