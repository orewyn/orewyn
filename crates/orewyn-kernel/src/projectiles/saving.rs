//! What is saved of a shot, and the shot that is made of it again
//! ([ADR-0464](../../../../docs/adr/ADR-0464-shots-are-saved-with-their-chunk.md)).

use orewyn_shared::world::{SavedArrow, SavedEntity, SavedRocket, SavedShot};
use uuid::Uuid;

use super::ammo::Ammo;
use super::bow::{CRITICAL, FLAGS};
use super::gateway::Passage;
use super::launch::narrow;
use super::rocket::ANGLED;
use super::volley::DANGEROUS;
use super::{Arrow, Enchanted, Flight, Shot, Thrown};
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Metadata, MetadataValue};

/// The metadata indexes of the item that a thrown thing shows, of whether an arrow sticks
/// and of the loyalty of a trident.
const ITEM: u8 = 8;
const IN_GROUND: u8 = 10;
const LOYALTY: u8 = 11;
/// An arrow does its speed times this as damage without enchantments.
const BASE_DAMAGE: f64 = 2.0;
/// Vanilla loads a part of a motion beyond this as none.
const FASTEST: f64 = 10.0;

impl Shot {
    /// A saved motion as the flight may take it.
    pub(crate) fn sane(motion: [f64; 3]) -> [f64; 3] {
        // A NaN is not within the bounds either.
        motion.map(|v| if v.abs() <= FASTEST { v } else { 0.0 })
    }

    /// How it moves a tick.
    pub(crate) fn velocity(&self) -> [f64; 3] {
        self.flight.velocity
    }

    /// Whether it is saved. A shulker bullet is not.
    pub(crate) fn is_saved(&self) -> bool {
        // ponytail: a bullet loses its target on unload. Upgrade path: save its target and
        // way, as vanilla does.
        self.kind != Thrown::ShulkerBullet
    }

    /// What a chunk holds of it, with the stack that a thrown thing shows.
    pub(crate) fn record(&self, shown: &[Metadata]) -> SavedShot {
        let angled = shown.contains(&(ANGLED, MetadataValue::Bool(true)));
        let shown = shown.iter().find_map(|(index, value)| match value {
            MetadataValue::Item(stack) if *index == ITEM => Some(stack),
            _ => None,
        });
        let held = match &self.arrow {
            Some(arrow) => arrow.item.as_ref().or(arrow.tipped.as_ref()),
            None => shown,
        };
        SavedShot {
            rocket: self.rocket.map(|r| SavedRocket {
                life: r.life,
                lifetime: r.lifetime,
                angled,
            }),
            dangerous: self.kind == Thrown::BlueWitherSkull,
            owner: self.thrower.map(Uuid::into_bytes),
            left_owner: self.left_owner,
            item: held.map(ItemStack::to_bytes).unwrap_or_default(),
            arrow: self.arrow.as_ref().map(|a| SavedArrow {
                in_ground: self.flight.stuck,
                life: u16::try_from(a.stuck_for).unwrap_or(u16::MAX),
                shake: a.shakes,
                pickup: a.item.is_some(),
                damage: BASE_DAMAGE + f64::from(a.enchanted.damage),
                critical: a.critical,
                pierce: a.enchanted.piercing,
                spent: a.spent,
                burning: a.enchanted.burning,
                crossbow: a.crossbow,
                weapon: Vec::new(),
                knockback: a.enchanted.knockback,
                channeling: a.enchanted.channeling,
                loyalty: a.enchanted.loyalty,
            }),
        }
    }
}

impl Thrown {
    /// The kind that flies as an entity of this type.
    pub(crate) fn of_entity(name: &str) -> Option<Self> {
        [
            Self::Arrow,
            Self::Trident,
            Self::Snowball,
            Self::IceBall,
            Self::Egg,
            Self::EnderPearl,
            Self::SplashPotion,
            Self::LingeringPotion,
            Self::ExperienceBottle,
            Self::WindCharge,
            Self::SmallFireball,
            Self::LlamaSpit,
            Self::Rocket,
            Self::LargeFireball,
            Self::WitherSkull,
            Self::DragonFireball,
            Self::BreezeWindCharge,
        ]
        .into_iter()
        .find(|k| k.entity() == name || (*k == Self::Arrow && name == "spectral_arrow"))
    }
}

impl State {
    fn stack(&self, bytes: &[u8]) -> Option<ItemStack> {
        let items = self.worlds.item_data().ok()?;
        items.format.as_ref()?.read_stack(&items.table, bytes)
    }

    /// The shot that `saved` was, and what clients are told of one that another program
    /// wrote.
    pub(crate) fn revive_shot(&self, saved: &SavedEntity) -> Option<(Box<Shot>, Vec<Metadata>)> {
        let shot = saved.shot.as_deref()?;
        let kind = match Thrown::of_entity(&saved.kind)? {
            Thrown::WitherSkull if shot.dangerous => Thrown::BlueWitherSkull,
            kind => kind,
        };
        if matches!(kind, Thrown::Arrow | Thrown::Trident) != shot.arrow.is_some()
            || (kind == Thrown::Rocket) != shot.rocket.is_some()
        {
            return None;
        }
        let item = self.stack(&shot.item);
        // A stack that cannot be read keeps the entity as it is in its chunk.
        if item.is_none() && !shot.item.is_empty() {
            return None;
        }
        let mut told = Vec::new();
        // What a tipped arrow gives is read off its stack.
        let ammo = (kind == Thrown::Arrow).then(|| self.ammo(item.as_ref()));
        let arrow = shot.arrow.as_ref().map(|a| {
            let ours = saved.state.is_some();
            let (arrow, about) = self.revive_arrow(kind, a, item.as_ref(), ammo.as_ref(), ours);
            told = about;
            arrow
        });
        if shot.arrow.is_none()
            && let Some(item) = &item
            && !kind.gusts()
        {
            told.push((ITEM, MetadataValue::Item(item.clone())));
        }
        if kind == Thrown::BlueWitherSkull {
            told.push((DANGEROUS, MetadataValue::Bool(true)));
        }
        let potion = match kind {
            Thrown::SplashPotion | Thrown::LingeringPotion => {
                item.as_ref().map(|i| Box::new(self.potion_of(i)))
            }
            _ => ammo.and_then(|ammo| ammo.potion),
        };
        let rocket = shot.rocket.map(|r| {
            if r.angled {
                told.push((ANGLED, MetadataValue::Bool(true)));
            }
            self.revive_rocket(r, item.as_ref())
        });
        let motion = Shot::sane(saved.motion.into());
        let mut flight = match shot.rocket {
            Some(r) => Flight::rocket(saved.position.into(), motion, r.angled),
            None => kind.flight(saved.position.into(), motion),
        };
        flight.stuck = shot.arrow.as_ref().is_some_and(|a| a.in_ground);
        let thrower = shot.owner.map(Uuid::from_bytes);
        let shot = Shot {
            kind,
            flight,
            owner: thrower.and_then(|t| self.players.get(&t).copied()),
            thrower,
            left_owner: shot.left_owner,
            calm: kind.calm(),
            gateway: Passage::default(),
            arrow,
            rocket,
            potion,
            seek: None,
            wait: super::impact::Wait::default(),
        };
        let told = if saved.state.is_some() {
            Vec::new()
        } else {
            told
        };
        Some((Box::new(shot), told))
    }

    /// The arrow part of a saved shot, with what clients are told of it. `ours` says that
    /// Orewyn wrote it.
    fn revive_arrow(
        &self,
        kind: Thrown,
        a: &SavedArrow,
        item: Option<&ItemStack>,
        ammo: Option<&Ammo>,
        ours: bool,
    ) -> (Arrow, Vec<Metadata>) {
        let weapon = self.stack(&a.weapon).map(|w| self.shooting(&w));
        // Vanilla keeps the base and adds Power off the weapon when it hits.
        let power = weapon.as_ref().map_or(0.0, |w| w.damage);
        let enchanted = Enchanted {
            damage: narrow(a.damage - BASE_DAMAGE) + power,
            knockback: weapon.as_ref().map_or(a.knockback, |w| w.knockback),
            burning: a.burning,
            piercing: a.pierce,
            passed: Vec::new(),
            loyalty: match (item, kind) {
                (Some(stack), Thrown::Trident) if !ours => self.shooting(stack).loyalty,
                _ => a.loyalty,
            },
            returning: false,
            channeling: weapon.as_ref().map_or(a.channeling, |w| w.channeling),
        };
        let mut told = enchanted.metadata();
        let flags = if a.critical { CRITICAL } else { 0 };
        told.push((FLAGS, MetadataValue::Byte(flags)));
        told.push((IN_GROUND, MetadataValue::Bool(a.in_ground)));
        told.extend(ammo.and_then(Ammo::metadata));
        if kind == Thrown::Trident {
            let loyalty = i8::try_from(enchanted.loyalty).unwrap_or(i8::MAX);
            told.push((LOYALTY, MetadataValue::Byte(loyalty)));
        }
        let arrow = Arrow {
            item: item.cloned().filter(|_| a.pickup),
            tipped: ammo
                .and_then(|ammo| ammo.tipped.clone())
                .filter(|_| !a.pickup),
            critical: a.critical,
            stuck_for: a.life.into(),
            shakes: a.shake,
            spent: a.spent,
            crossbow: a.crossbow,
            enchanted,
            killed: Vec::new(),
        };
        (arrow, told)
    }
}
