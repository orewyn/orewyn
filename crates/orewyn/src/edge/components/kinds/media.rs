//! Sounds, songs, compasses, potions, fuels and mobs.

use crate::protocol::generated::types::{
    BrewingFuel, CookingFuel, GlobalPos, Instrument, JukeboxSong, LodestoneTracker, MobVisibility,
    PotionContents, SoundEvent,
};
use crate::protocol::{Either, Identifier, Nbt, NbtCompound, Position, PrefixedVec};

use crate::edge::components::form::{Form, Opt, Or, Record, Req, Std, Stored, record};
use crate::edge::components::refs::{Entry, Holder, Set};
use crate::edge::components::registries::Registries;

record!(SoundEvent {
    location as "sound_id": Req(Std),
    fixed_range as "range": Opt(Std),
});
record!(Instrument {
    sound as "sound_event": Req(Holder("sound_event")),
    use_duration: Req(Std),
    range: Req(Std),
    durability_damage: Or(crate::protocol::VarInt(0), Std),
    description: Req(Std),
});
record!(JukeboxSong {
    sound as "sound_event": Req(Holder("sound_event")),
    description: Req(Std),
    length_in_seconds: Req(Std),
    comparator_output: Req(Std),
});

impl Stored for Position {
    fn load(nbt: &Nbt, _: &Registries) -> Option<Self> {
        let Nbt::IntArray(at) = nbt else {
            return None;
        };
        let [x, y, z]: [i32; 3] = at.as_slice().try_into().ok()?;
        Self::new(x, y, z).ok()
    }

    fn save(&self, _: &Registries) -> Option<Nbt> {
        Some(Nbt::IntArray(vec![self.x(), self.y(), self.z()]))
    }
}

record!(GlobalPos {
    dimension: Req(Std),
    pos: Req(Std),
});
record!(LodestoneTracker {
    target: Opt(Std),
    tracked: Or(true, Std),
});

/// Vanilla also takes the potion's name alone.
impl Record for PotionContents {
    fn put(&self, into: &mut NbtCompound, regs: &Registries) -> Option<()> {
        use crate::edge::components::form::Field;
        if let Some(potion) = &self.potion {
            into.insert("potion", Entry("potion").save(potion, regs)?);
        }
        Opt(Std).put(into, "custom_color", &self.custom_color, regs)?;
        let empty = PrefixedVec::default();
        Or(empty, Std).put(into, "custom_effects", &self.custom_effects, regs)?;
        Opt(Std).put(into, "custom_name", &self.custom_name, regs)
    }

    fn take(from: &NbtCompound, regs: &Registries) -> Option<Self> {
        use crate::edge::components::form::Field;
        Some(Self {
            potion: Opt(Entry("potion")).take(from, "potion", regs)?,
            custom_color: Opt(Std).take(from, "custom_color", regs)?,
            custom_effects: Or(PrefixedVec::default(), Std).take(from, "custom_effects", regs)?,
            custom_name: Opt(Std).take(from, "custom_name", regs)?,
        })
    }
}

impl Stored for PotionContents {
    fn load(nbt: &Nbt, regs: &Registries) -> Option<Self> {
        match nbt.as_compound() {
            Some(c) => Self::take(c, regs),
            None => Some(Self {
                potion: Some(Entry("potion").load(nbt, regs)?),
                custom_color: None,
                custom_effects: PrefixedVec::default(),
                custom_name: None,
            }),
        }
    }

    fn save(&self, regs: &Registries) -> Option<Nbt> {
        crate::edge::components::form::save_record(self, regs)
    }
}

/// A constant, or the name of a provider.
impl<T: Stored> Stored for Either<T, Identifier> {
    fn load(nbt: &Nbt, regs: &Registries) -> Option<Self> {
        match nbt {
            Nbt::String(_) => Identifier::load(nbt, regs).map(Either::Right),
            _ => T::load(nbt, regs).map(Either::Left),
        }
    }

    fn save(&self, regs: &Registries) -> Option<Nbt> {
        match self {
            Either::Left(constant) => constant.save(regs),
            Either::Right(provider) => provider.save(regs),
        }
    }
}

record!(CookingFuel {
    burn_time: Req(Std),
    speed_multiplier: Req(Std),
});
record!(BrewingFuel {
    uses: Req(Std),
    speed_multiplier: Req(Std),
});
record!(MobVisibility {
    targeting_entity_types: Req(Set("entity_type")),
    visibility: Req(Std),
});
