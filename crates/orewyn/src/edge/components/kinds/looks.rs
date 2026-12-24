//! How an item looks: models, tooltips, banners, trims and fireworks.

use crate::protocol::generated::types::{
    ArmorTrim, BannerLayer, BannerPattern, CustomModelData, FireworkExplosion, Fireworks,
    PaintingVariant, TooltipDisplay, TrimMaterial, TrimPattern,
};
use crate::protocol::{PrefixedVec, VarInt};

use crate::edge::components::form::{Opt, Or, Req, Std, record};
use crate::edge::components::refs::{Entry, Holder};
use crate::edge::components::values::{Each, Unsigned};

record!(CustomModelData {
    floats: Or(PrefixedVec::default(), Std),
    flags: Or(PrefixedVec::default(), Std),
    strings: Or(PrefixedVec::default(), Std),
    colors: Or(PrefixedVec::default(), Std),
});
record!(TooltipDisplay {
    split_lines: Or(true, Std),
    hide_tooltip: Or(false, Std),
    hidden_components: Or(PrefixedVec::default(), Each(Entry("data_component_type"))),
});
record!(BannerPattern {
    asset_id: Req(Std),
    translation_key: Req(Std),
});
record!(BannerLayer {
    pattern: Req(Holder("banner_pattern")),
    color: Req(Std),
});
record!(TrimMaterial {
    palette_id: Req(Std),
    description: Req(Std),
});
record!(TrimPattern {
    asset_id: Req(Std),
    description: Req(Std),
    decal: Req(Std),
});
record!(ArmorTrim {
    material: Req(Holder("trim_material")),
    pattern: Req(Holder("trim_pattern")),
});
record!(FireworkExplosion {
    shape: Req(Std),
    colors: Or(PrefixedVec::default(), Std),
    fade_colors: Or(PrefixedVec::default(), Std),
    has_trail: Or(false, Std),
    has_twinkle: Or(false, Std),
});
record!(Fireworks {
    flight_duration: Or(VarInt(0), Unsigned),
    explosions: Or(PrefixedVec::default(), Std),
});
record!(PaintingVariant {
    width: Req(Std),
    height: Req(Std),
    asset_id: Req(Std),
    title: Opt(Std),
    author: Opt(Std),
});
