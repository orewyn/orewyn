//! What plugins make and move of the things that the core runs: loose items, primed TNT,
//! experience orbs, projectiles, falling blocks, minecarts and the bees of hives.

use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::Pos;
use uuid::Uuid;

use crate::kernel::EntityId;
use crate::kernel::blocks::write::Editor;
use crate::kernel::item_flow::{Cause, Holder};
use crate::kernel::shoulders::ShoulderMove;
use crate::kernel::tick::State;
use crate::kernel::vehicle::chunk_at;
use crate::model::item::{ItemStack, SummonData};

/// One thing that a plugin makes or moves, as vanilla's own would be.
#[derive(Debug, Clone)]
pub enum EntityDeed {
    /// A loose item on its way.
    Item {
        /// Where it starts.
        at: [f64; 3],
        /// In blocks per tick.
        velocity: [f64; 3],
        /// Its stack.
        stack: Box<ItemStack>,
        /// Ticks until a player can pick it up.
        delay: u32,
    },
    /// Experience orbs.
    Experience {
        /// Where they start.
        at: [f64; 3],
        /// What they are worth together.
        points: u32,
    },
    /// Primed TNT.
    Tnt {
        /// The block that it is primed in.
        pos: Pos,
        /// Ticks until it explodes.
        fuse: u16,
        /// Who is to blame.
        by: Option<EntityId>,
    },
    /// What an item shoots, out of nothing.
    Projectile {
        /// Where it starts.
        at: [f64; 3],
        /// In blocks per tick.
        velocity: [f64; 3],
        /// The item that says what it is.
        item: Box<ItemStack>,
        /// Who shot it.
        by: Option<EntityId>,
    },
    /// A block that falls.
    FallingBlock {
        /// The block position that it starts from.
        pos: Pos,
        /// The block state that it looks as.
        state: u32,
    },
    /// A minecart at rest.
    Cart {
        /// Its feet.
        at: [f64; 3],
        /// Which one.
        kind: CartKind,
        /// The entity NBT that its item gives it.
        data: Option<Vec<u8>>,
    },
    /// A mob, as `summon` makes it.
    Summon {
        /// Its feet.
        at: [f64; 3],
        /// Where it looks to.
        yaw: f32,
        /// A vanilla entity type without `minecraft:`.
        kind: String,
        /// What its NBT says of it.
        data: Option<Box<SummonData>>,
    },
    /// Items out of a loose stack.
    Take {
        /// The loose item.
        uuid: Uuid,
        /// At most this many.
        count: u8,
    },
    /// What fits of a loose stack into a container.
    MoveInto {
        /// The loose item.
        uuid: Uuid,
        /// The block of the container.
        into: Pos,
    },
    /// A new velocity for a minecart.
    Push {
        /// The cart.
        uuid: Uuid,
        /// In blocks per tick.
        velocity: [f64; 3],
    },
    /// A living entity into a beehive.
    EnterHive {
        /// The block of the hive.
        hive: Pos,
        /// The entity.
        uuid: Uuid,
        /// The ticks that it is to stay, as vanilla's `min_ticks_in_hive`.
        min_ticks: u32,
    },
    /// A parrot onto a player's shoulder, or back off it.
    Shoulder {
        /// The player.
        player: EntityId,
        /// The left shoulder, not the right.
        left: bool,
        /// Which way.
        way: ShoulderMove,
    },
    /// A bee out of a beehive.
    LeaveHive {
        /// The block of the hive.
        hive: Pos,
        /// Which of its `bees`, from 0.
        index: u32,
        /// Where it comes out.
        at: [f64; 3],
        /// Whether it left its nectar behind.
        delivered: bool,
    },
}

impl State {
    /// Carries out a deed. Nothing happens where no chunk is loaded or what it names is gone.
    pub(crate) fn entity_deed(&mut self, world: &str, deed: EntityDeed) {
        match deed {
            EntityDeed::Item {
                at,
                velocity,
                stack,
                delay,
            } if self.loaded_at(world, at) => {
                self.making(Cause::Plugin, |state| {
                    state.spawn_item(world, at, velocity, *stack, delay);
                });
            }
            EntityDeed::Projectile {
                at,
                velocity,
                item,
                by,
            } if self.loaded_at(world, at) => {
                self.plugin_shot(world, at, velocity, &item, by);
            }
            EntityDeed::Cart { at, kind, data } if self.loaded_at(world, at) => {
                self.plugin_cart(world, at, kind, data.as_deref());
            }
            EntityDeed::LeaveHive {
                hive,
                index,
                at,
                delivered,
            } if self.loaded_at(world, at) => {
                let index = usize::try_from(index).unwrap_or(usize::MAX);
                self.plugin_leave_hive(world, hive, index, at, delivered);
            }
            EntityDeed::Experience { at, points } if self.loaded_at(world, at) => {
                self.award_experience(world, at, points);
            }
            EntityDeed::Summon {
                at,
                yaw,
                kind,
                data,
            } if self.loaded_at(world, at) => {
                self.making(Cause::Plugin, |state| {
                    state.summon_mob(world, &kind, at, yaw, data.map(|d| *d));
                });
            }
            EntityDeed::Item { .. }
            | EntityDeed::Summon { .. }
            | EntityDeed::Experience { .. }
            | EntityDeed::Projectile { .. }
            | EntityDeed::Cart { .. }
            | EntityDeed::LeaveHive { .. } => {}
            EntityDeed::EnterHive {
                hive,
                uuid,
                min_ticks,
            } => self.plugin_enter_hive(world, hive, uuid, min_ticks),
            EntityDeed::Shoulder { player, left, way } => {
                self.plugin_shoulder(world, player, left, way);
            }
            EntityDeed::Tnt { pos, fuse, by } => self.plugin_tnt(world, pos, fuse, by),
            EntityDeed::FallingBlock { pos, state } => self.plugin_fall(world, pos, state),
            EntityDeed::Take { uuid, count } => self.take_loose(world, uuid, count),
            EntityDeed::MoveInto { uuid, into } => self.move_loose_into(world, uuid, into),
            EntityDeed::Push { uuid, velocity } => self.push_cart(world, uuid, velocity),
        }
    }

    fn loaded_at(&self, world: &str, at: [f64; 3]) -> bool {
        let chunks = self.chunks.get(world);
        chunks.is_some_and(|c| c.full(chunk_at(at)).is_some())
    }

    /// Tells the item flow that a plugin is why the items of an entity change.
    pub(crate) fn plugin_made(&mut self, uuid: Uuid) {
        let flow = &mut self.inventories.flow;
        flow.note(Holder::Entity(uuid), None, Cause::Plugin);
    }

    fn plugin_tnt(&mut self, world: &str, pos: Pos, fuse: u16, by: Option<EntityId>) {
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        if let Some(chunks) = self.chunks.get_mut(world) {
            Editor::new(chunks, changed).spawn_loose_tnt(pos, fuse, by);
        }
    }

    fn plugin_fall(&mut self, world: &str, pos: Pos, state: u32) {
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        if let Some(chunks) = self.chunks.get_mut(world) {
            Editor::new(chunks, changed).spawn_falling(pos, state);
        }
    }

    /// The loose stack with `uuid` in a world, and its entity.
    pub(crate) fn loose_stack(&mut self, world: &str, uuid: Uuid) -> Option<(EntityId, ItemStack)> {
        let (id, entity) = self.entities.named(uuid)?;
        let stack = entity.loose.as_ref()?.item()?;
        (entity.world() == world).then(|| (id, stack.clone()))
    }

    /// Leaves `left` of a loose stack, or removes it.
    pub(crate) fn leave_loose(&mut self, id: EntityId, left: u8) {
        if left == 0 {
            self.remove_entity(id);
        } else {
            self.set_count(id, left);
        }
    }

    fn take_loose(&mut self, world: &str, uuid: Uuid, count: u8) {
        if let Some((id, stack)) = self.loose_stack(world, uuid) {
            self.plugin_made(uuid);
            self.leave_loose(id, stack.count.saturating_sub(count));
        }
    }
}
