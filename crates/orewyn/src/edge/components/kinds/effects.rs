//! Status effects and what eating or dying with an item does.

use crate::protocol::generated::types::{
    ConsumeEffect, MobEffectDetails, MobEffectInstance, StewEffect,
};
use crate::protocol::{Nbt, NbtCompound, VarInt};

use crate::edge::components::form::{Field, Opt, Or, Record, Req, Std, Stored, record, stored_record};
use crate::edge::components::refs::{Entry, Holder, Set};
use crate::edge::components::registries::Registries;
use crate::edge::components::values::Unsigned;

record!(StewEffect {
    effect as "id": Req(Entry("mob_effect")),
    duration: Or(VarInt(160), Std),
});

impl Record for MobEffectDetails {
    fn put(&self, into: &mut NbtCompound, regs: &Registries) -> Option<()> {
        Or(VarInt(0), Unsigned).put(into, "amplifier", &self.amplifier, regs)?;
        Or(VarInt(0), Std).put(into, "duration", &self.duration, regs)?;
        Or(false, Std).put(into, "ambient", &self.ambient, regs)?;
        Or(true, Std).put(into, "show_particles", &self.show_particles, regs)?;
        Req(Std).put(into, "show_icon", &self.show_icon, regs)?;
        if let Some(hidden) = &self.hidden_effect {
            into.insert("hidden_effect", hidden.save(regs)?);
        }
        Some(())
    }

    fn take(from: &NbtCompound, regs: &Registries) -> Option<Self> {
        let show_particles = Or(true, Std).take(from, "show_particles", regs)?;
        let hidden: Option<Self> = Opt(Std).take(from, "hidden_effect", regs)?;
        Some(Self {
            amplifier: Or(VarInt(0), Unsigned).take(from, "amplifier", regs)?,
            duration: Or(VarInt(0), Std).take(from, "duration", regs)?,
            ambient: Or(false, Std).take(from, "ambient", regs)?,
            show_particles,
            show_icon: Or(show_particles, Std).take(from, "show_icon", regs)?,
            hidden_effect: hidden.map(Box::new),
        })
    }
}

stored_record!(MobEffectDetails);

/// The details are entries of the effect's own compound.
impl Record for MobEffectInstance {
    fn put(&self, into: &mut NbtCompound, regs: &Registries) -> Option<()> {
        Req(Entry("mob_effect")).put(into, "id", &self.effect, regs)?;
        self.details.put(into, regs)
    }

    fn take(from: &NbtCompound, regs: &Registries) -> Option<Self> {
        Some(Self {
            effect: Req(Entry("mob_effect")).take(from, "id", regs)?,
            details: MobEffectDetails::take(from, regs)?,
        })
    }
}

stored_record!(MobEffectInstance);

impl Stored for ConsumeEffect {
    fn load(nbt: &Nbt, regs: &Registries) -> Option<Self> {
        let map = nbt.as_compound()?;
        let kind = map.get("type")?.as_str()?;
        match kind.strip_prefix("minecraft:").unwrap_or(kind) {
            "apply_effects" => Some(Self::ApplyEffects {
                effects: Req(Std).take(map, "effects", regs)?,
                probability: Or(1.0, Std).take(map, "probability", regs)?,
            }),
            "remove_effects" => Some(Self::RemoveEffects {
                effects: Req(Set("mob_effect")).take(map, "effects", regs)?,
            }),
            "clear_all_effects" => Some(Self::ClearAllEffects),
            "teleport_randomly" => Some(Self::TeleportRandomly {
                diameter: Or(16.0, Std).take(map, "diameter", regs)?,
                directional_particles: Or(true, Std).take(map, "directional_particles", regs)?,
            }),
            "play_sound" => Some(Self::PlaySound {
                sound: Req(Holder("sound_event")).take(map, "sound", regs)?,
            }),
            _ => None,
        }
    }

    fn save(&self, regs: &Registries) -> Option<Nbt> {
        let mut map = NbtCompound::new();
        let kind = match self {
            Self::ApplyEffects {
                effects,
                probability,
            } => {
                Req(Std).put(&mut map, "effects", effects, regs)?;
                Or(1.0, Std).put(&mut map, "probability", probability, regs)?;
                "apply_effects"
            }
            Self::RemoveEffects { effects } => {
                Req(Set("mob_effect")).put(&mut map, "effects", effects, regs)?;
                "remove_effects"
            }
            Self::ClearAllEffects => "clear_all_effects",
            Self::TeleportRandomly {
                diameter,
                directional_particles,
            } => {
                Or(16.0, Std).put(&mut map, "diameter", diameter, regs)?;
                let key = "directional_particles";
                Or(true, Std).put(&mut map, key, directional_particles, regs)?;
                "teleport_randomly"
            }
            Self::PlaySound { sound } => {
                Req(Holder("sound_event")).put(&mut map, "sound", sound, regs)?;
                "play_sound"
            }
            _ => return None,
        };
        map.insert("type", Nbt::String(format!("minecraft:{kind}")));
        Some(Nbt::Compound(map))
    }
}
