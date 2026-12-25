//! The block entities of test blocks and test instance blocks, under vanilla's keys.

use super::{VanillaContainers, decode, int};
use crate::model::{TestBlockMode, TestFormat, TestInstance, TestProgress};
use crate::wire::{Encode as _, Nbt, NbtCompound};
use orewyn_shared::world::behaviour::StructureRotation;

fn bytes(c: &NbtCompound) -> Vec<u8> {
    let mut out = Vec::new();
    c.encode(&mut out);
    out
}

fn string(c: &NbtCompound, key: &str) -> Option<String> {
    match c.get(key) {
        Some(Nbt::String(s)) => Some(s.clone()),
        _ => None,
    }
}

impl TestFormat for VanillaContainers {
    fn test_block(&self, mode: TestBlockMode, message: &str, powered: bool) -> Vec<u8> {
        bytes(
            &NbtCompound::default()
                .with("id", Nbt::String("minecraft:test_block".to_owned()))
                .with("mode", Nbt::String(mode.name().to_owned()))
                .with("message", Nbt::String(message.to_owned()))
                .with("powered", Nbt::Byte(powered.into())),
        )
    }

    fn test_instance(&self, data: &TestInstance) -> Vec<u8> {
        let mut settings = NbtCompound::default()
            .with("size", Nbt::IntArray(data.size.to_vec()))
            .with("rotation", Nbt::String(data.rotation.name().to_owned()))
            .with("ignore_entities", Nbt::Byte(data.ignore_entities.into()))
            .with("status", Nbt::String(data.status.name().to_owned()));
        if let Some(test) = &data.test {
            settings.insert("test", Nbt::String(test.clone()));
        }
        let id = Nbt::String("minecraft:test_instance_block".to_owned());
        let c = NbtCompound::default().with("id", id);
        bytes(&c.with("data", Nbt::Compound(settings)))
    }

    fn read_test_message(&self, nbt: &[u8]) -> String {
        string(&decode(nbt), "message").unwrap_or_default()
    }

    fn read_test_instance(&self, nbt: &[u8]) -> TestInstance {
        let Some(Nbt::Compound(c)) = decode(nbt).remove("data") else {
            return TestInstance::default();
        };
        let size = match c.get("size") {
            Some(Nbt::IntArray(a)) => <[i32; 3]>::try_from(a.as_slice()).unwrap_or_default(),
            _ => [0; 3],
        };
        let rotation = match string(&c, "rotation").as_deref() {
            Some("clockwise_90") => StructureRotation::Clockwise90,
            Some("180") => StructureRotation::Half,
            Some("counterclockwise_90") => StructureRotation::Counterclockwise90,
            _ => StructureRotation::None,
        };
        let status = match string(&c, "status").as_deref() {
            Some("running") => TestProgress::Running,
            Some("finished") => TestProgress::Finished,
            _ => TestProgress::Cleared,
        };
        TestInstance {
            test: string(&c, "test"),
            size,
            rotation,
            ignore_entities: int(c.get("ignore_entities")).unwrap_or(0) != 0,
            status,
        }
    }
}
