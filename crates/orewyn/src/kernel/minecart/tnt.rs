//! What a TNT minecart does beside the ride that all carts share (`MinecartTNT`): what lights
//! its fuse, what sets it off at once and how strong its explosion is.

use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::{BlockView as _, Effect};
use orewyn_shared::world::game_rules::{TNT_EXPLODES, TNT_EXPLOSION_DROP_DECAY};

use super::{Cart, HEIGHT, WIDTH, block_of};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::write::Editor;
use crate::kernel::explosion::Blast;
use crate::kernel::store::EntityId;

/// The fuse of a cart that was lit.
const FUSE: i16 = 80;
/// The square of the level speed above which a knock sets the cart off.
const HARD: f64 = 0.01_f32 as f64;
/// The fall, in blocks, that sets the cart off.
const HARD_FALL: f64 = 3.0;
/// The most of the speed that adds to the explosion.
const FASTEST: f64 = 5.0;
/// What a cart is inside of by less than this, it only touches.
const TOUCH: f64 = 1.0e-5;

impl Cart {
    fn level_speed_square(&self) -> f64 {
        let [x, _, z] = self.velocity;
        x * x + z * z
    }

    /// Whether it moves so fast that a knock sets TNT off.
    pub(super) fn moves_hard(&self) -> bool {
        self.level_speed_square() >= HARD
    }

    /// Counts the fall of a move that went `dy` up, and ends it on the ground. Water breaks
    /// every fall.
    pub(super) fn fall(&mut self, dy: f64, water: bool) {
        let on_ground = self.on_ground;
        let CartKind::Tnt { fall, .. } = &mut self.kind else {
            return;
        };
        if water {
            *fall = 0.0;
        } else if dy < 0.0 {
            *fall -= dy;
        }
        if on_ground && *fall > 0.0 {
            self.impact.landed = Some(std::mem::take(fall));
        }
    }

    /// Ends the fall without a landing.
    pub(super) fn stand(&mut self) {
        if let CartKind::Tnt { fall, .. } = &mut self.kind {
            *fall = 0.0;
        }
    }

    /// A blow of `amount` that does not take the cart away (`VehicleEntity.hurtServer`).
    pub(super) fn hurt(&mut self, amount: f32) {
        self.hurt_dir = -self.hurt_dir;
        self.hurt_time = 10;
        self.damage += amount * 10.0;
        self.changed = true;
    }

    pub(super) const fn fuse(&self) -> Option<i16> {
        match self.kind {
            CartKind::Tnt { fuse, .. } => Some(fuse),
            _ => None,
        }
    }

    fn set_fuse(&mut self, ticks: i16) {
        if let CartKind::Tnt { fuse, .. } = &mut self.kind {
            *fuse = ticks;
        }
    }
}

impl Editor<'_> {
    /// What one tick does to the TNT cart `number` after it moved; `activated` over a powered
    /// activator rail. Returns whether it is gone. Other carts pass through unchanged.
    pub(super) fn step_tnt_cart(&mut self, number: u64, cart: &mut Cart, activated: bool) -> bool {
        if cart.fuse().is_none() {
            return false;
        }
        if let Some(fall) = cart.impact.landed.take().filter(|&f| f >= HARD_FALL)
            && self.detonate(cart, (fall / 10.0) * (fall / 10.0))
        {
            return true;
        }
        if activated && cart.fuse() == Some(-1) {
            self.light(number, cart);
        }
        self.burn_tnt_cart(number, cart);
        match cart.fuse() {
            Some(left @ 1..) => cart.set_fuse(left - 1),
            Some(0) if self.detonate(cart, cart.level_speed_square()) => return true,
            _ => {}
        }
        cart.impact.sideways && cart.moves_hard() && self.detonate(cart, cart.level_speed_square())
    }

    /// Fire and lava that the cart stands in hurt it, which lights it.
    fn burn_tnt_cart(&mut self, number: u64, cart: &mut Cart) {
        let [x, y, z] = cart.position;
        let half = WIDTH / 2.0;
        let low = block_of([x - half + TOUCH, y + TOUCH, z - half + TOUCH]);
        let high = block_of([x + half - TOUCH, y + HEIGHT - TOUCH, z + half - TOUCH]);
        let (mut fire, mut lava) = (0.0_f32, false);
        for bx in low[0]..=high[0] {
            for by in low[1]..=high[1] {
                for bz in low[2]..=high[2] {
                    let state = self.chunks.state([bx, by, bz]);
                    let name = state.and_then(|s| self.chunks.registry()?.block_name(s));
                    match name {
                        Some("minecraft:fire") => fire = fire.max(1.0),
                        Some("minecraft:soul_fire") => fire = fire.max(2.0),
                        Some("minecraft:lava") => lava = true,
                        _ => {}
                    }
                }
            }
        }
        // ponytail: any lava block that the cart reaches into, whatever its level.
        for amount in [fire, if lava { 4.0 } else { 0.0 }] {
            if amount <= 0.0 {
                continue;
            }
            cart.hurt(amount);
            self.wreck_tnt_cart(number, cart, None);
        }
        if lava && let CartKind::Tnt { fall, .. } = &mut cart.kind {
            *fall *= 0.5;
        }
    }

    /// Lights the fuse, unless the world lets no TNT explode.
    fn light(&mut self, number: u64, cart: &mut Cart) {
        if !self.chunks.game_rules().bool(TNT_EXPLODES) {
            return;
        }
        cart.set_fuse(FUSE);
        self.changed.primed.push(number);
        let providers = self.chunks.providers.blocks.iter();
        let sounds = providers.into_iter().find_map(|b| b.explosion_sounds());
        if let Some([lit, _]) = sounds {
            let at = block_of(cart.position);
            self.changed.cues.push(Cue::new(at, Effect::Sound(lit)));
        }
    }

    /// What would break the cart, and lights it instead: fire, an explosion or a blow while it
    /// moves (`MinecartTNT.destroy`). The fuse is short and random.
    pub(super) fn wreck_tnt_cart(&mut self, number: u64, cart: &mut Cart, by: Option<EntityId>) {
        if cart.fuse() != Some(-1) {
            return;
        }
        self.light(number, cart);
        if cart.fuse() != Some(-1) {
            cart.owner = cart.owner.or(by);
        }
        // As in vanilla, a world that lets no TNT explode still gives it the fuse.
        let random = &mut self.chunks.blasts;
        let fuse = random.next_int(20) + random.next_int(20);
        cart.set_fuse(i16::try_from(fuse).unwrap_or(FUSE));
    }

    /// Sets the cart off at once, `speed_square` adding to its power. Returns whether it is
    /// gone: a world that lets no TNT explode takes a lit cart away and leaves another.
    pub(super) fn detonate(&mut self, cart: &Cart, speed_square: f64) -> bool {
        let CartKind::Tnt {
            fuse, power, speed, ..
        } = cart.kind
        else {
            return false;
        };
        let rules = self.chunks.game_rules();
        if !rules.bool(TNT_EXPLODES) {
            return fuse > -1;
        }
        let decay = rules.bool(TNT_EXPLOSION_DROP_DECAY);
        let extra = self.chunks.blasts.next_double() * 1.5 * speed_square.sqrt().min(FASTEST);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "vanilla's radius is a float"
        )]
        let radius = (f64::from(power) + f64::from(speed) * extra) as f32;
        self.changed.blasts.push(Blast {
            center: cart.position,
            radius,
            decay,
            owner: cart.owner,
            respawn_point: false,
            spares_rails: fuse > -1,
        });
        true
    }
}
