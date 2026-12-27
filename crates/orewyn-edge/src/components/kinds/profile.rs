//! Player heads.

use crate::protocol::generated::types::{
    GameProfile, PartialProfile, PlayerSkinPatch, ProfileProperty, ResolvableProfile,
};
use crate::protocol::{Either, Nbt, NbtCompound, PrefixedVec};

use crate::edge::components::form::{Field, Opt, Or, Record, Req, Std, Stored, record};
use crate::edge::components::registries::Registries;

record!(ProfileProperty {
    name: Req(Std),
    value: Req(Std),
    signature: Opt(Std),
});
record!(GameProfile {
    id: Req(Std),
    name: Req(Std),
    properties: Or(PrefixedVec::default(), Std),
});
record!(PartialProfile {
    name: Opt(Std),
    id: Opt(Std),
    properties: Or(PrefixedVec::default(), Std),
});

/// The model is `slim` or `wide`.
impl Record for PlayerSkinPatch {
    fn put(&self, into: &mut NbtCompound, regs: &Registries) -> Option<()> {
        Opt(Std).put(into, "texture", &self.body, regs)?;
        Opt(Std).put(into, "cape", &self.cape, regs)?;
        Opt(Std).put(into, "elytra", &self.elytra, regs)?;
        if let Some(slim) = self.slim_model {
            let model = if slim { "slim" } else { "wide" };
            into.insert("model", Nbt::String(model.to_owned()));
        }
        Some(())
    }

    fn take(from: &NbtCompound, regs: &Registries) -> Option<Self> {
        let slim_model = match from.get("model") {
            Some(model) => Some(match model.as_str()? {
                "slim" => true,
                "wide" => false,
                _ => return None,
            }),
            None => None,
        };
        Some(Self {
            body: Opt(Std).take(from, "texture", regs)?,
            cape: Opt(Std).take(from, "cape", regs)?,
            elytra: Opt(Std).take(from, "elytra", regs)?,
            slim_model,
        })
    }
}

/// The profile's entries and the skin's share one compound; a profile with an ID and a name is
/// complete. Vanilla also takes a name alone.
impl Stored for ResolvableProfile {
    fn load(nbt: &Nbt, regs: &Registries) -> Option<Self> {
        let named;
        let map = match nbt {
            Nbt::String(_) => {
                named = NbtCompound::new().with("name", nbt.clone());
                &named
            }
            _ => nbt.as_compound()?,
        };
        let complete = map.get("id").is_some() && map.get("name").is_some();
        let profile = if complete {
            Either::Left(GameProfile::take(map, regs)?)
        } else {
            Either::Right(PartialProfile::take(map, regs)?)
        };
        Some(Self {
            profile,
            skin_patch: PlayerSkinPatch::take(map, regs)?,
        })
    }

    fn save(&self, regs: &Registries) -> Option<Nbt> {
        let mut map = NbtCompound::new();
        match &self.profile {
            Either::Left(complete) => complete.put(&mut map, regs)?,
            Either::Right(partial) => partial.put(&mut map, regs)?,
        }
        self.skin_patch.put(&mut map, regs)?;
        Some(Nbt::Compound(map))
    }
}
