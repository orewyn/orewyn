//! What the test does with the armour stands, frames, paintings and carts that a player
//! placed.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::Uuid;
use orewyn::cmd::Entity as Seated;
use orewyn::entities::Placed;
use orewyn::items::EquipmentSlot;
use orewyn::prelude::*;
use orewyn::schematic::Entity;

const AT: [f64; 3] = [0.5, 63.0, 0.5];

pub(crate) fn near(ctx: &mut Ctx) -> Result<(WorldHandle, Vec<Placed>), Error> {
    let world = ctx.world("orewyn:world")?;
    Ok((world, ctx.placed_entities(world, AT, 32.0)?))
}

/// Seats each of `who` on the first cart or boat of `kind`.
pub(crate) fn board(ctx: &mut Ctx, who: &[Seated], kind: &str) -> Result<(), Error> {
    let (_, all) = near(ctx)?;
    let Some(vehicle) = all.iter().find(|p| p.kind == kind) else {
        return Ok(());
    };
    let vehicle = vehicle.uuid;
    who.iter()
        .try_for_each(|one| ctx.mount_any(one.uuid, vehicle))
}

fn line(p: &Placed) -> String {
    let id = |item: Option<&Item>| item.map_or("-", Item::id).replace("minecraft:", "");
    format!(
        "{} yaw={} turn={} head={} hand={} frame={}",
        p.kind,
        p.rotation.yaw,
        p.turn,
        id(p.worn(EquipmentSlot::Head)),
        id(p.worn(EquipmentSlot::MainHand)),
        id(p.framed()),
    )
}

/// One line for each, then `listed`.
pub(crate) fn list(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let (world, all) = near(ctx)?;
    for p in &all {
        ctx.tell(player, &line(p))?;
    }
    let none = ctx.placed_entities(world, [100.0, 63.0, 0.0], 1.0)?;
    ctx.tell(player, &format!("listed {} {}", all.len(), none.len()))
}

pub(crate) fn decorate(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let (world, all) = near(ctx)?;
    for p in &all {
        match p.kind.as_str() {
            "armor_stand" => {
                ctx.turn_stand(world, p.uuid, [45.0, 0.0])?;
                let worn = [
                    (EquipmentSlot::Head, Some(Item::new("golden_helmet"))),
                    (EquipmentSlot::MainHand, Some(Item::new("stick"))),
                ];
                ctx.dress_stand(world, p.uuid, &worn)?;
            }
            "item_frame" => ctx.set_frame(world, p.uuid, Some(&Item::new("diamond")), 2)?,
            // Calls that name the wrong kind do nothing.
            _ => ctx.turn_stand(world, p.uuid, [45.0, 0.0])?,
        }
    }
    let turn = ctx.set_frame(world, Uuid::default(), None, 8);
    let stack = ctx.set_frame(
        world,
        Uuid::default(),
        Some(&Item::new("diamond").count(2)),
        0,
    );
    let refused = [turn.is_err(), stack.is_err()];
    ctx.tell(player, &format!("decorated, refused {refused:?}"))
}

/// Places a stand whose head players are shut out of: vanilla's `DisabledSlots`.
pub(crate) fn lock(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    // Network NBT: a compound with no name that holds one int.
    let mut data = Vec::from([10, 3, 0, 13]);
    data.extend(b"DisabledSlots");
    data.extend((1_i32 << 4).to_be_bytes());
    data.push(0);
    let stand = Entity {
        pos: Vec3::new(2.5, 0.0, -1.5),
        id: "minecraft:armor_stand".into(),
        data,
    };
    ctx.restore_entities(world, [0, 63, 0], &[stand])?;
    ctx.tell(player, "locked")
}

/// Places a stand with a custom name and the tag `marked`, as a map of vanilla holds one.
pub(crate) fn mark(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    // Network NBT: a compound with no name that holds a list of strings and a string.
    let mut data = Vec::from([10, 9, 0, 4]);
    data.extend(b"Tags");
    data.extend([8, 0, 0, 0, 1, 0, 6]);
    data.extend(b"marked");
    data.extend([8, 0, 10]);
    data.extend(b"CustomName");
    data.extend([0, 4]);
    data.extend(b"Post");
    data.push(0);
    let stand = Entity {
        pos: [2.5, 0.0, -2.5].into(),
        id: "minecraft:armor_stand".into(),
        data,
    };
    ctx.restore_entities(world, [0, 63, 0], &[stand])?;
    ctx.tell(player, "marked")
}

/// Places a red cushion at `2 63 -2`.
pub(crate) fn cushion(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    let cushion = Entity {
        pos: [2.5, 0.0, -1.5].into(),
        id: "minecraft:cushion".into(),
        // Network NBT: a compound with no name that holds the string `color`.
        data: b"\x0a\x08\x00\x05color\x00\x03red\x00".to_vec(),
    };
    ctx.restore_entities(world, [0, 63, 0], &[cushion])?;
    ctx.tell(player, "cushioned")
}

/// Tells `player` the colour of each cushion, seats the player on the first, or takes them all up.
pub(crate) fn cushions(ctx: &mut Ctx, player: PlayerHandle, what: &str) -> Result<(), Error> {
    let (world, all) = near(ctx)?;
    for p in all.iter().filter(|p| p.kind == "cushion") {
        match what {
            "remove" => ctx.remove_placed(world, p.uuid)?,
            _ => ctx.tell(player, &format!("cushion {:032x} {:?}", p.uuid.0, p.color))?,
        }
    }
    ctx.tell(player, "cushions done")
}

/// Tells `player` which cushion it hits or uses.
pub(crate) fn reached(ctx: &mut Ctx, player: PlayerHandle, how: &str, target: &HitTarget) {
    if let HitTarget::Entity(e) = target
        && e.kind == "cushion"
    {
        let _ = ctx.tell(player, &format!("{how} cushion {:032x}", e.uuid.0));
    }
}

pub(crate) fn strip(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
    let (world, all) = near(ctx)?;
    for p in &all {
        match p.kind.as_str() {
            "armor_stand" => ctx.dress_stand(world, p.uuid, &[(EquipmentSlot::Head, None)])?,
            "item_frame" => ctx.set_frame(world, p.uuid, None, 0)?,
            _ => {}
        }
    }
    ctx.tell(player, "stripped")
}
