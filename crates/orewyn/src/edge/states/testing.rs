//! The screens of test blocks and test instance blocks.

use super::world::setup;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::model::{
    ClientAction, TestAction, TestBlockMode, TestDescription, TestInstance, TestProgress,
};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::TestInstanceBlockStatus;
use crate::protocol::generated::types::{
    Rotation, TestBlockMode as WireMode, TestInstanceAction, TestInstanceStatus, Vec3i,
};
use crate::protocol::{Nbt, NbtCompound, NbtList, Position, TextComponent, VarInt, marker};
use orewyn_shared::world::behaviour::StructureRotation;

fn block(p: Position) -> [i32; 3] {
    [p.x(), p.y(), p.z()]
}

/// The action that a packet reports, if it is from one of these screens.
pub(crate) fn action(packet: &Serverbound) -> Option<ClientAction> {
    match packet {
        Serverbound::SetTestBlock(s) => Some(ClientAction::SetTestBlock {
            pos: block(s.pos),
            mode: match s.mode {
                WireMode::Start => TestBlockMode::Start,
                WireMode::Log => TestBlockMode::Log,
                WireMode::Fail => TestBlockMode::Fail,
                WireMode::Accept => TestBlockMode::Accept,
            },
            message: s.message.as_str().to_owned(),
        }),
        Serverbound::TestInstanceBlockAction(a) => Some(ClientAction::TestInstance {
            pos: block(a.pos),
            action: match a.action {
                TestInstanceAction::Init => TestAction::Init,
                TestInstanceAction::Query => TestAction::Query,
                TestInstanceAction::Set => TestAction::Set,
                TestInstanceAction::Reset => TestAction::Reset,
                TestInstanceAction::Save => TestAction::Save,
                TestInstanceAction::Export => TestAction::Export,
                TestInstanceAction::Run => TestAction::Run,
            },
            data: Box::new(TestInstance {
                test: a.data.test.as_ref().map(|t| t.as_str().to_owned()),
                size: [a.data.size.x.0, a.data.size.y.0, a.data.size.z.0],
                rotation: match a.data.rotation {
                    Rotation::None => StructureRotation::None,
                    Rotation::Clockwise90 => StructureRotation::Clockwise90,
                    Rotation::Clockwise180 => StructureRotation::Half,
                    Rotation::Counterclockwise90 => StructureRotation::Counterclockwise90,
                },
                ignore_entities: a.data.ignore_entities,
                status: match a.data.status {
                    TestInstanceStatus::Cleared => TestProgress::Cleared,
                    TestInstanceStatus::Running => TestProgress::Running,
                    TestInstanceStatus::Finished => TestProgress::Finished,
                },
            }),
        }),
        _ => None,
    }
}

/// Vanilla's `GameTestInstance.describe` of a test of a function, one row a line, the values
/// in blue. `None` is the screen's "No such test".
fn describe(test: Option<&TestDescription>) -> Result<TextComponent, EdgeError> {
    let translate = |key: &str| NbtCompound::default().with("translate", Nbt::String(key.into()));
    let Some(test) = test else {
        let none = translate("test_instance.description.no_test");
        let red = none.with("color", Nbt::String("red".to_owned()));
        return TextComponent::from_nbt(Nbt::Compound(red)).map_err(|e| setup(&e));
    };
    let literal = |v: &str| NbtCompound::default().with("text", Nbt::String(v.to_owned()));
    let kind = if test.function.is_some() {
        "function"
    } else {
        "block_based"
    };
    let mut values = vec![("type", translate(&format!("test_instance.type.{kind}")))];
    values.extend(test.function.as_deref().map(|f| ("function", literal(f))));
    values.extend([
        ("structure", literal(&test.structure)),
        ("batch", literal(&test.environment)),
        ("dimension", literal("minecraft:overworld")),
    ]);
    let mut rows = Vec::new();
    for (key, value) in values {
        let value = value.with("color", Nbt::String("blue".to_owned()));
        let with = NbtList::new(vec![Nbt::Compound(value)]).map_err(|e| setup(&e))?;
        let row = translate(&format!("test_instance.description.{key}"));
        rows.push(Nbt::Compound(row.with("with", Nbt::List(with))));
        rows.push(Nbt::Compound(literal("\n")));
    }
    let list = NbtList::new(rows).map_err(|e| setup(&e))?;
    let all = literal("").with("extra", Nbt::List(list));
    TextComponent::from_nbt(Nbt::Compound(all)).map_err(|e| setup(&e))
}

/// Tells the screen of a test instance block about the test that is typed into it.
pub(crate) async fn status(
    io: &mut Io<marker::Play>,
    test: Option<&TestDescription>,
    size: Option<[i32; 3]>,
) -> Result<(), EdgeError> {
    io.send(&TestInstanceBlockStatus {
        status: describe(test)?,
        size: size.map(|[x, y, z]| Vec3i {
            x: VarInt(x),
            y: VarInt(y),
            z: VarInt(z),
        }),
    })
    .await?;
    Ok(())
}
