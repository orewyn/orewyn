//! How an item is used, eaten, mined with and worn.

use crate::protocol::generated::types::{
    Consumable, DamageReduction, Equippable, Food, ItemDamageFunction, ItemUseAnimation, Tool,
    ToolRule, UseCooldown, UseEffects,
};
use crate::protocol::{PrefixedVec, VarInt};

use crate::edge::components::form::{Opt, Or, Req, Std, record};
use crate::edge::components::refs::{Holder, Set};

record!(UseEffects {
    can_sprint: Or(false, Std),
    interact_vibrations: Or(true, Std),
    speed_multiplier: Or(0.2, Std),
});
record!(Food {
    nutrition: Req(Std),
    saturation: Req(Std),
    can_always_eat: Or(false, Std),
});
record!(Consumable {
    consume_seconds: Or(1.6, Std),
    animation: Or(ItemUseAnimation::Eat, Std),
    sound: Opt(Holder("sound_event")),
    has_consume_particles: Or(true, Std),
    on_consume_effects: Or(PrefixedVec::default(), Std),
});
record!(UseCooldown {
    seconds: Req(Std),
    cooldown_group: Opt(Std),
});
record!(ToolRule {
    blocks: Req(Set("block")),
    speed: Opt(Std),
    correct_for_drops: Opt(Std),
});
record!(Tool {
    rules: Req(Std),
    default_mining_speed: Or(1.0, Std),
    damage_per_block: Or(VarInt(1), Std),
    can_destroy_blocks_in_creative: Or(true, Std),
});
record!(Equippable {
    slot: Req(Std),
    equip_sound: Opt(Holder("sound_event")),
    asset_id: Opt(Std),
    camera_overlay: Opt(Std),
    allowed_entities: Opt(Set("entity_type")),
    dispensable: Or(true, Std),
    swappable: Or(true, Std),
    damage_on_hurt: Or(true, Std),
    equip_on_interact: Or(false, Std),
    can_be_sheared: Or(false, Std),
    shearing_sound: Opt(Holder("sound_event")),
});
record!(DamageReduction {
    horizontal_blocking_angle: Or(90.0, Std),
    damage_types as "type": Opt(Set("damage_type")),
    base: Req(Std),
    factor: Req(Std),
});
record!(ItemDamageFunction {
    threshold: Req(Std),
    base: Req(Std),
    factor: Req(Std),
});
