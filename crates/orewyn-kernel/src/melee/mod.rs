//! Melee between players: the fighters, their cooldown and shields, and the hits that land
//! ([ADR-0266](../../../../docs/adr/ADR-0266-melee-damage-is-a-kernel-pipeline-with-stage-events.md)).
//! The rules themselves are the pure module [`crate::kernel::combat`].

use crate::kernel::claims::BlockHolding;
use crate::kernel::cooldowns::Cooldowns;
use std::collections::BTreeMap;

use crate::model::full_health;
use crate::model::item::ItemStack;
use crate::model::{EffectChange, EquipmentSlot, Hand};

use crate::kernel::combat::{Exposure, Living, Traits, fall_damage};
use crate::kernel::effects::Shown;
use crate::kernel::entities::{Dying, Fallen};
use crate::kernel::hunger::Hunger;
use crate::kernel::split::Numbers;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod around;
mod ask;
mod attack;
mod blow;
mod commanded;
mod enchanted;
mod held_use;
mod hurt;
mod land;
mod looking;
mod mace;
mod on_hit;
mod range;
mod reach;
mod spear;
mod split;
mod strength;
mod using;
mod wear;

pub(crate) use ask::decide;
pub(crate) use blow::{Blow, OnHit, Projectile};
pub(crate) use hurt::MOB_DAMAGE;
pub(super) use land::{Struck, velocity_of};

const PLAYER_HEALTH: f32 = 20.0;

/// What combat keeps about one player.
#[derive(Debug)]
pub(crate) struct Fighter {
    pub(crate) living: Living,
    /// The tick of the last attack, swing or item change; `None` is a full cooldown.
    reset: Option<u64>,
    /// The item in the main hand at the last tick.
    held: String,
    /// The tick since which a shield is up, and its hand.
    raised: Option<(u64, Hand)>,
    /// The highest point since the player last stood or floated.
    peak: Option<f64>,
    /// What the clients know about the status effects.
    pub(crate) shown: Shown,
    /// The square of the horizontal distance of the last move.
    speed_sq: f64,
    /// What a spear reads: the way of the last move and the spear that is held up.
    spear: spear::Held,
    /// Fire, air, cold and the fall so far.
    exposure: Exposure,
    pub(crate) hunger: Hunger,
    /// The goat horn or spyglass in use.
    held_use: Option<held_use::HeldUse>,
    /// The item that a plugin holds in use on a block.
    pub(crate) block: BlockHolding,
    /// What the player cannot use for now.
    pub(crate) cooldowns: Cooldowns,
}

impl Fighter {
    /// Fire, air, cold and the fall so far.
    pub(crate) fn exposure(&self) -> Exposure {
        self.exposure
    }
}

impl Default for Fighter {
    fn default() -> Self {
        let traits = Traits {
            player: true,
            ..Traits::default()
        };
        Self {
            shown: Shown::default(),
            living: Living::new(PLAYER_HEALTH, traits),
            reset: None,
            held: String::new(),
            raised: None,
            peak: None,
            speed_sq: 0.0,
            spear: spear::Held::default(),
            exposure: Exposure::default(),
            hunger: Hunger::default(),
            held_use: None,
            block: BlockHolding::default(),
            cooldowns: Cooldowns::default(),
        }
    }
}

/// The fighters and the hits that wait for the plugins.
#[derive(Debug, Default)]
pub(crate) struct Melee {
    pub(crate) fighters: crate::kernel::tracked::Tracked<Fighter>,
    /// Hits that a plugin watches: they are decided in the next tick.
    pub(crate) asked: Vec<Blow>,
    /// Deaths of mobs that a plugin watches, raised in the next tick: who, by whom and how.
    pub(crate) dying: Vec<Dying>,
    /// What each death that was asked about leaves, by number.
    pub(crate) fallen: BTreeMap<u64, Fallen>,
    /// Hits that were asked about, by number.
    waiting: BTreeMap<u64, Blow>,
    pub(crate) numbered: Numbers,
    /// The cooldown at the packet of each attack that a plugin watches, by action number.
    swings: BTreeMap<u64, Option<u64>>,
    /// Changes of effects that a plugin watches, raised in the next tick.
    pub(crate) effect_changes: Vec<(EntityId, (EffectChange, Option<String>))>,
}

impl Melee {
    pub(crate) fn forget(&mut self, player: EntityId) {
        self.fighters.remove(&player);
    }
}

impl State {
    /// The health to save: none for one who is dead.
    pub(crate) fn saved_health(&self, player: EntityId) -> f32 {
        if self.deaths.is_dead(player) {
            return 0.0;
        }
        let living = self.living_of(player);
        living.map_or_else(full_health, |l| l.health)
    }

    /// Gives a player who joins the health that it left with.
    pub(crate) fn restore_health(&mut self, player: EntityId, health: f32) {
        let living = self.living(player);
        living.health = health.min(living.max_health());
    }

    /// What a player carries from tick to tick about its surroundings.
    pub(crate) fn exposure(&mut self, player: EntityId) -> &mut Exposure {
        &mut self.fighter(player).exposure
    }

    /// The fall damage of a landing, which depends on the effects of the player.
    pub(crate) fn fall_damage_of(&mut self, player: EntityId, fallen: f64, softened: f32) -> f32 {
        fall_damage(&self.fighter(player).living, fallen, softened)
    }

    pub(crate) fn fighter(&mut self, player: EntityId) -> &mut Fighter {
        self.melee.fighters.entry(player).or_default()
    }

    /// The state of a player as a living entity, to change its effects.
    pub(crate) fn living(&mut self, player: EntityId) -> &mut Living {
        &mut self.fighter(player).living
    }

    /// The same, to read; `None` before anything touched it.
    pub(crate) fn living_of(&self, player: EntityId) -> Option<&Living> {
        self.melee.fighters.get(&player).map(|f| &f.living)
    }

    pub(crate) fn living_and_shown(&mut self, player: EntityId) -> (&mut Living, &mut Shown) {
        let fighter = self.fighter(player);
        (&mut fighter.living, &mut fighter.shown)
    }

    /// The name of what a player holds or wears in a slot.
    pub(crate) fn item_in(&self, player: EntityId, slot: EquipmentSlot) -> Option<String> {
        self.stack_in(player, slot).map(|s| s.kind.name.clone())
    }

    fn stack_in(&self, player: EntityId, slot: EquipmentSlot) -> Option<ItemStack> {
        let inventory = self.inventories.players.get(&player)?;
        inventory.shown(slot).cloned()
    }

    /// A changed item in the main hand resets the cooldown and lowers its shield.
    pub(crate) fn sync_held(&mut self, player: EntityId) {
        let inventory = self.inventories.players.get(&player);
        let item = inventory.and_then(|i| i.shown(EquipmentSlot::MainHand));
        let held = item.map_or("", |s| s.kind.name.as_str());
        let tick = self.tick;
        let fighter = self.melee.fighters.entry(player).or_default();
        if fighter.held != held {
            held.clone_into(&mut fighter.held);
            fighter.reset = Some(tick);
            fighter.raised = fighter.raised.filter(|(_, hand)| *hand == Hand::Off);
        }
    }

    /// Once a tick: invulnerability runs out, and changed items are noticed.
    pub(crate) fn tick_melee(&mut self) {
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for player in players {
            self.fighter(player).living.tick_invulnerability();
            self.sync_held(player);
        }
    }

    /// A swing of the arm restarts the cooldown, as in vanilla.
    pub(crate) fn melee_swung(&mut self, player: EntityId) {
        let tick = self.tick;
        self.fighter(player).reset = Some(tick);
    }

    /// The player uses the item in a hand: a shield goes up.
    pub(crate) fn raise_shield(&mut self, player: EntityId, hand: Hand) {
        // A switch before this use counts now, so the next tick does not lower this shield.
        self.sync_held(player);
        let Some(stack) = self.stack_in(player, hand.slot()) else {
            return;
        };
        if stack.kind.name == "minecraft:shield" && !self.cooling(player, &stack) {
            let tick = self.tick;
            self.fighter(player).raised = Some((tick, hand));
        }
    }

    /// The player stopped using its item.
    pub(crate) fn lower_shield(&mut self, player: EntityId) {
        self.fighter(player).raised = None;
    }

    /// Keeps the cooldown of an attack whose event is decided later: the swing packet that
    /// follows it restarts the cooldown first.
    pub(crate) fn queued_attack(&mut self, player: EntityId, seq: u64) {
        let since = self.since_reset(player);
        self.melee.swings.insert(seq, since);
    }

    pub(super) fn since_reset(&mut self, player: EntityId) -> Option<u64> {
        let tick = self.tick;
        self.fighter(player).reset.map(|t| tick.saturating_sub(t))
    }
}
