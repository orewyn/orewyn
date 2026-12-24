//! What an item does in a fight.

use crate::protocol::generated::types::{
    AttackRange, AttributeDisplay, AttributeModifierEntry, BlocksAttacks, DamageReduction,
    EquipmentSlotGroup, ItemDamageFunction, KineticCondition, KineticWeapon, PiercingWeapon,
    SwingAnimationType, SwingStyle, Weapon,
};
use crate::protocol::{Nbt, NbtCompound, PrefixedVec, VarInt};

use crate::edge::components::form::{Opt, Or, Record, Req, Std, Stored, record, stored_record};
use crate::edge::components::refs::{Entry, Holder, Set};
use crate::edge::components::registries::Registries;

record!(Weapon {
    item_damage_per_attack: Or(VarInt(1), Std),
    disable_blocking_for_seconds: Or(0.0, Std),
});
record!(AttackRange {
    min_reach: Or(0.0, Std),
    max_reach: Or(3.0, Std),
    min_creative_reach: Or(0.0, Std),
    max_creative_reach: Or(5.0, Std),
    hitbox_margin: Or(0.3, Std),
    mob_factor: Or(1.0, Std),
});
record!(SwingStyle {
    kind as "type": Or(SwingAnimationType::Whack, Std),
    duration: Or(VarInt(6), Std),
});
record!(PiercingWeapon {
    deals_knockback: Or(true, Std),
    dismounts: Or(false, Std),
    sound: Opt(Holder("sound_event")),
    hit_sound: Opt(Holder("sound_event")),
});
record!(KineticCondition {
    max_duration_ticks: Req(Std),
    min_speed: Or(0.0, Std),
    min_relative_speed: Or(0.0, Std),
});
record!(KineticWeapon {
    contact_cooldown_ticks: Or(VarInt(10), Std),
    delay_ticks: Or(VarInt(0), Std),
    dismount_conditions: Opt(Std),
    knockback_conditions: Opt(Std),
    damage_conditions: Opt(Std),
    forward_movement: Or(0.0, Std),
    damage_multiplier: Or(1.0, Std),
    sound: Opt(Holder("sound_event")),
    hit_sound: Opt(Holder("sound_event")),
});
record!(BlocksAttacks {
    block_delay_seconds: Or(0.0, Std),
    disable_cooldown_scale: Or(1.0, Std),
    damage_reductions: Or(default_reductions(), Std),
    item_damage: Or(ItemDamageFunction { threshold: 1.0, base: 0.0, factor: 1.0 }, Std),
    bypassed_by: Opt(Set("damage_type")),
    block_sound: Opt(Holder("sound_event")),
    disable_sound as "disabled_sound": Opt(Holder("sound_event")),
});

fn default_reductions() -> PrefixedVec<DamageReduction> {
    let all = DamageReduction {
        horizontal_blocking_angle: 90.0,
        damage_types: None,
        base: 0.0,
        factor: 1.0,
    };
    PrefixedVec::new(vec![all]).unwrap_or_default()
}

impl Stored for AttributeDisplay {
    fn load(nbt: &Nbt, regs: &Registries) -> Option<Self> {
        let map = nbt.as_compound()?;
        match map.get("type")?.as_str()? {
            "default" => Some(Self::Default),
            "hidden" => Some(Self::Hidden),
            "override" => Some(Self::Override {
                text: Stored::load(map.get("value")?, regs)?,
            }),
            _ => None,
        }
    }

    fn save(&self, regs: &Registries) -> Option<Nbt> {
        let name = |n: &str| NbtCompound::new().with("type", Nbt::String(n.to_owned()));
        Some(Nbt::Compound(match self {
            Self::Default => name("default"),
            Self::Hidden => name("hidden"),
            Self::Override { text } => name("override").with("value", text.save(regs)?),
            _ => return None,
        }))
    }
}

impl Record for AttributeModifierEntry {
    fn put(&self, into: &mut NbtCompound, regs: &Registries) -> Option<()> {
        use crate::edge::components::form::{Field, Form};
        into.insert("type", Entry("attribute").save(&self.attribute, regs)?);
        Req(Std).put(into, "id", &self.id, regs)?;
        Req(Std).put(into, "amount", &self.amount, regs)?;
        Req(Std).put(into, "operation", &self.operation, regs)?;
        Or(EquipmentSlotGroup::Any, Std).put(into, "slot", &self.slot, regs)?;
        Or(AttributeDisplay::Default, Std).put(into, "display", &self.display, regs)
    }

    fn take(from: &NbtCompound, regs: &Registries) -> Option<Self> {
        use crate::edge::components::form::Field;
        Some(Self {
            attribute: Req(Entry("attribute")).take(from, "type", regs)?,
            id: Req(Std).take(from, "id", regs)?,
            amount: Req(Std).take(from, "amount", regs)?,
            operation: Req(Std).take(from, "operation", regs)?,
            slot: Or(EquipmentSlotGroup::Any, Std).take(from, "slot", regs)?,
            display: Or(AttributeDisplay::Default, Std).take(from, "display", regs)?,
        })
    }
}

stored_record!(AttributeModifierEntry);
