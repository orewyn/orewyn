//! Books and signs. A text that no filter changed is stored as it is.

use crate::protocol::generated::types::{
    DyeColor, FilterableString, FilterableText, FilterableTitle, SignText, WrittenBookContent,
};
use crate::protocol::{Nbt, NbtCompound, PrefixedVec, TextComponent, VarInt};

use crate::edge::components::form::{Always, Field, Form, Opt, Or, Req, Std, Stored, record};
use crate::edge::components::registries::Registries;
use crate::edge::components::values::Each;

/// `{raw, filtered}`, or only the value.
macro_rules! filterable {
    ($($ty:ident),+) => {$(
        impl Stored for $ty {
            fn load(nbt: &Nbt, regs: &Registries) -> Option<Self> {
                match nbt.as_compound().filter(|c| c.get("raw").is_some()) {
                    Some(c) => Some(Self {
                        raw: Req(Std).take(c, "raw", regs)?,
                        filtered: Opt(Std).take(c, "filtered", regs)?,
                    }),
                    None => Some(Self {
                        raw: Stored::load(nbt, regs)?,
                        filtered: None,
                    }),
                }
            }

            fn save(&self, regs: &Registries) -> Option<Nbt> {
                let mut c = NbtCompound::new();
                Req(Std).put(&mut c, "raw", &self.raw, regs)?;
                Opt(Std).put(&mut c, "filtered", &self.filtered, regs)?;
                Some(Nbt::Compound(c))
            }
        }
    )+};
}

filterable!(FilterableString, FilterableText, FilterableTitle);

record!(WrittenBookContent {
    title: Req(Std),
    author: Req(Std),
    generation: Or(VarInt(0), Std),
    pages: Or(PrefixedVec::default(), Std),
    resolved: Or(false, Std),
});

/// The four lines of one side of a sign.
struct Lines;

impl Form<[TextComponent; 4]> for Lines {
    fn load(&self, nbt: &Nbt, regs: &Registries) -> Option<[TextComponent; 4]> {
        let lines: PrefixedVec<TextComponent, 4> = Each(Std).load(nbt, regs)?;
        lines.into_vec().try_into().ok()
    }

    fn save(&self, lines: &[TextComponent; 4], regs: &Registries) -> Option<Nbt> {
        let lines: PrefixedVec<TextComponent, 4> = PrefixedVec::new(lines.to_vec()).ok()?;
        Each(Std).save(&lines, regs)
    }
}

record!(SignText {
    messages: Req(Lines),
    filtered_messages: Opt(Lines),
    color: Always(Or(DyeColor::Black, Std)),
    has_glowing_text: Always(Or(false, Std)),
});
