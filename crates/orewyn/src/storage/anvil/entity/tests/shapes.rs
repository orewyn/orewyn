//! One compound for each family, with the names and types of a vanilla save.

use crate::protocol::{Nbt, NbtCompound, NbtList};

use super::Family;

type Check = fn(&Family) -> bool;

fn list(items: Vec<Nbt>) -> Nbt {
    Nbt::List(NbtList::new(items).unwrap_or_default())
}

fn text(s: &str) -> Nbt {
    Nbt::String(s.into())
}

fn compound(entries: Vec<(&str, Nbt)>) -> NbtCompound {
    entries
        .into_iter()
        .fold(NbtCompound::new(), |c, (k, v)| c.with(k, v))
}

/// The fields every entity has.
pub fn base(id: &str) -> NbtCompound {
    compound(vec![
        ("id", text(id)),
        (
            "Pos",
            list([1.5, -60.0, 2.5].into_iter().map(Nbt::Double).collect()),
        ),
        ("Motion", list(vec![Nbt::Double(0.0); 3])),
        ("Rotation", list(vec![Nbt::Float(90.0), Nbt::Float(0.0)])),
        ("fall_distance", Nbt::Double(0.0)),
        ("Fire", Nbt::Short(0)),
        ("Air", Nbt::Short(300)),
        ("OnGround", Nbt::Byte(1)),
        ("Invulnerable", Nbt::Byte(0)),
        ("PortalCooldown", Nbt::Int(0)),
        ("UUID", Nbt::IntArray(vec![1, -2, 3, -4])),
        ("CustomName", text("Shiny")),
        ("Tags", list(vec![text("kept")])),
        ("data", Nbt::Compound(compound(vec![("note", Nbt::Int(1))]))),
    ])
}

fn with(id: &str, entries: Vec<(&str, Nbt)>) -> NbtCompound {
    entries.into_iter().fold(base(id), |c, (k, v)| c.with(k, v))
}

fn stack() -> Nbt {
    Nbt::Compound(compound(vec![
        ("id", text("minecraft:apple")),
        ("count", Nbt::Int(1)),
    ]))
}

fn block() -> Nbt {
    Nbt::Compound(compound(vec![
        ("id", text("minecraft:oak_log")),
        (
            "properties",
            Nbt::Compound(compound(vec![("axis", text("x"))])),
        ),
    ]))
}

fn display(id: &str, entries: Vec<(&str, Nbt)>) -> NbtCompound {
    let shared = vec![
        ("transformation", Nbt::Compound(NbtCompound::new())),
        ("interpolation_duration", Nbt::Int(3)),
        ("start_interpolation", Nbt::Int(0)),
        ("teleport_duration", Nbt::Int(5)),
        ("billboard", text("center")),
        ("view_range", Nbt::Float(2.0)),
        ("shadow_radius", Nbt::Float(1.0)),
        ("shadow_strength", Nbt::Float(0.5)),
        ("width", Nbt::Float(1.0)),
        ("height", Nbt::Float(2.0)),
        ("glow_color_override", Nbt::Int(-1)),
        (
            "brightness",
            Nbt::Compound(compound(vec![("sky", Nbt::Int(15))])),
        ),
    ];
    with(id, shared.into_iter().chain(entries).collect())
}

fn displays() -> Vec<(NbtCompound, Check)> {
    let text_fields = vec![
        ("text", text("hello")),
        ("line_width", Nbt::Int(100)),
        ("background", Nbt::Int(1_073_741_824)),
        ("text_opacity", Nbt::Byte(-56)),
        ("shadow", Nbt::Byte(1)),
        ("see_through", Nbt::Byte(1)),
        ("default_background", Nbt::Byte(0)),
        ("alignment", text("left")),
    ];
    vec![
        (
            display("minecraft:block_display", vec![("block_state", block())]),
            |f| matches!(f, Family::BlockDisplay(d) if d.block_state.is_some()),
        ),
        (
            display(
                "minecraft:item_display",
                vec![("item", stack()), ("item_display", text("ground"))],
            ),
            |f| matches!(f, Family::ItemDisplay(d) if d.context.as_deref() == Some("ground")),
        ),
        (display("minecraft:text_display", text_fields), |f| {
            matches!(f, Family::TextDisplay(d)
                if d.text.text_opacity == Some(-56) && d.display.view_range == Some(2.0))
        }),
    ]
}

fn drops() -> Vec<(NbtCompound, Check)> {
    let item = with(
        "minecraft:item",
        vec![
            ("Health", Nbt::Short(5)),
            ("Age", Nbt::Short(-32768)),
            ("PickupDelay", Nbt::Short(32767)),
            ("Owner", Nbt::IntArray(vec![1, 2, 3, 4])),
            ("Thrower", Nbt::IntArray(vec![5, 6, 7, 8])),
            ("Item", stack()),
        ],
    );
    let orb = with(
        "minecraft:experience_orb",
        vec![
            ("Health", Nbt::Short(5)),
            ("Age", Nbt::Short(700)),
            ("Value", Nbt::Short(7)),
            ("Count", Nbt::Int(2)),
        ],
    );
    let falling = with(
        "minecraft:falling_block",
        vec![
            ("BlockState", text("minecraft:sand")),
            ("Time", Nbt::Int(12)),
            ("DropItem", Nbt::Byte(0)),
            ("HurtEntities", Nbt::Byte(1)),
            ("FallHurtAmount", Nbt::Float(2.0)),
            ("FallHurtMax", Nbt::Int(40)),
            (
                "TileEntityData",
                Nbt::Compound(compound(vec![("n", Nbt::Int(1))])),
            ),
            ("CancelDrop", Nbt::Byte(1)),
        ],
    );
    vec![
        (
            item,
            |f| matches!(f, Family::Item(i) if i.age == Some(-32768)),
        ),
        (
            orb,
            |f| matches!(f, Family::ExperienceOrb(o) if o.value == Some(7)),
        ),
        (
            falling,
            |f| matches!(f, Family::FallingBlock(b) if b.cancel_drop == Some(true)),
        ),
    ]
}

fn hanging() -> Vec<(NbtCompound, Check)> {
    let pos = ("block_pos", Nbt::IntArray(vec![17, -59, 3]));
    let frame = |id: &str| {
        with(
            id,
            vec![
                pos.clone(),
                ("Facing", Nbt::Byte(2)),
                ("Item", stack()),
                ("ItemRotation", Nbt::Byte(3)),
                ("ItemDropChance", Nbt::Float(1.0)),
                ("Invisible", Nbt::Byte(0)),
                ("Fixed", Nbt::Byte(1)),
            ],
        )
    };
    let painting = with(
        "minecraft:painting",
        vec![
            pos.clone(),
            ("facing", Nbt::Byte(2)),
            ("variant", text("minecraft:kebab")),
        ],
    );
    let knot = with("minecraft:leash_knot", vec![pos.clone()]);
    let item_frame: Check = |f| matches!(f, Family::ItemFrame(i) if i.item_rotation == Some(3));
    vec![
        (frame("minecraft:item_frame"), item_frame),
        (frame("minecraft:glow_item_frame"), item_frame),
        (
            painting,
            |f| matches!(f, Family::Painting(p) if p.facing == Some(2)),
        ),
        (
            knot,
            |f| matches!(f, Family::LeashKnot(k) if k.block_pos.is_some()),
        ),
    ]
}

/// Every family with a check of one typed field.
pub fn all() -> Vec<(NbtCompound, Check)> {
    let interaction = with(
        "minecraft:interaction",
        vec![
            ("width", Nbt::Float(2.0)),
            ("height", Nbt::Float(3.0)),
            ("response", Nbt::Byte(1)),
            ("attack", Nbt::Compound(NbtCompound::new())),
            ("interaction", Nbt::Compound(NbtCompound::new())),
        ],
    );
    let stand = with(
        "minecraft:armor_stand",
        vec![
            ("equipment", Nbt::Compound(NbtCompound::new())),
            ("Invisible", Nbt::Byte(1)),
            ("Small", Nbt::Byte(1)),
            ("ShowArms", Nbt::Byte(1)),
            ("DisabledSlots", Nbt::Int(2_039_583)),
            ("NoBasePlate", Nbt::Byte(1)),
            ("Marker", Nbt::Byte(0)),
            ("Pose", Nbt::Compound(NbtCompound::new())),
        ],
    );
    let mut out: Vec<(NbtCompound, Check)> = vec![
        (
            interaction,
            |f| matches!(f, Family::Interaction(i) if i.response == Some(true)),
        ),
        (
            stand,
            |f| matches!(f, Family::ArmorStand(a) if a.marker == Some(false)),
        ),
    ];
    out.extend(displays());
    out.extend(drops());
    out.extend(hanging());
    out
}
