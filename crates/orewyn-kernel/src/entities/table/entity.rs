//! One entity of a world.

use std::collections::BTreeMap;

use orewyn_shared::world::mobs::{Life, MobAttributes, Tame};
use orewyn_shared::world::physics::Mover;
use uuid::Uuid;

use crate::kernel::drops::Loose;
use crate::kernel::entities::{Kept, Natural, anger, walker, wounds};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::EntityKey;
use crate::model::item::Gear;
use crate::model::{Metadata, Modifiers};

/// One entity.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts, not a state"
)]
pub(crate) struct Entity {
    /// Private: it names the table that holds the row, so nothing may write it.
    world: String,
    pub uuid: Uuid,
    pub kind: EntityKind,
    /// The extra number of its spawn packet.
    pub data: i32,
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    pub velocity: [f64; 3],
    pub on_ground: bool,
    /// The values that differ from the defaults of its type.
    pub metadata: Vec<Metadata>,
    /// The indices of the values that changed since the last tracking.
    pub changed: Vec<u8>,
    /// Whether the velocity is to be sent whatever the interval says.
    pub pushed: bool,
    /// Whether the next tracking sends its move and look whatever the interval says, as
    /// vanilla's `needsSync`.
    pub needs_sync: bool,
    pub vehicle: Option<EntityId>,
    /// In seat order.
    pub riders: Vec<EntityId>,
    /// What moves and picks up an item or an orb that lies loose.
    pub loose: Option<Loose>,
    /// The plugin's name for it, when a plugin spawned it.
    pub owner: Option<EntityKey>,
    /// The health and loot that its plugin gave it, for a plugin's mob with a body.
    pub body: Option<Box<orewyn_shared::world::MobBody>>,
    /// What plugins store on it, as `host:data` answers it.
    pub values: Vec<u8>,
    /// What flies, when it was thrown.
    pub shot: Option<Box<crate::kernel::projectiles::Shot>>,
    /// What physics keeps of a mob that walks.
    pub living: Option<Box<Mover>>,
    /// What the spawn cycle keeps of a mob that it spawned.
    pub natural: Option<Natural>,
    /// The attribute base values that plugins set, until the entity unloads.
    pub bases: BTreeMap<&'static str, f64>,
    /// The attribute modifiers that plugins added, which last as `bases` do.
    pub modifiers: Modifiers,
    /// What it holds and wears; `None` for a mob that neither does nor picks up.
    pub gear: Option<Box<Gear>>,
    /// What storage gave that the kernel does not run, to be written back.
    pub kept: Option<Box<Kept>>,
    /// The outside spawned or steers it, so it has no mind of its own.
    pub steered: bool,
    /// Vanilla's `NoAI`: it neither thinks nor moves by itself.
    pub no_ai: bool,
    /// The head yaw in degrees of a mob that turns its head apart from its body.
    pub head: Option<f32>,
    /// The age and love of an animal.
    pub life: Life,
    /// Who tamed it, and whether it sits.
    pub tame: Option<Tame>,
    /// What it has of its own, as the provider of its mobs gave it.
    pub attributes: Option<MobAttributes>,
    /// What its parents have, until it has its own.
    ///
    /// `ponytail:` not saved; a baby that unloads before its first tick takes new values.
    pub parents: Option<[MobAttributes; 2]>,
    /// The dye colours of its parents, until its mind gives it one.
    ///
    /// `ponytail:` not saved; a baby that unloads before its first tick keeps the colour of
    /// one parent.
    pub parent_colors: Option<[&'static str; 2]>,
    /// What hits left of it.
    pub wounds: wounds::Wounds,
    /// Whom it is angry at.
    pub anger: Option<anger::Anger>,
    /// The items that its mind has it look for, in place of those of its type.
    ///
    /// `ponytail:` not saved; the mind says them again.
    pub wants: Option<Box<[String]>>,
    /// The projectiles that it turns away, as bits of
    /// [`projectile_bit`](orewyn_shared::world::mobs::projectile_bit).
    ///
    /// `ponytail:` not saved; the mind says them again.
    pub turns_away: u32,
    /// The projectiles that it throws back, with the sound of it.
    ///
    /// `ponytail:` not saved; the mind says them again.
    pub throws_back: (u32, String),
    /// Breaks wooden doors in a hard world. `ponytail:` not saved; upgrade: `CanBreakDoors`.
    pub breaks_doors: bool,
    /// The player whose food made it fall in love.
    pub lover: Option<EntityId>,
    /// Who holds its leash: a player, or a knot of [`Entities::knots`].
    ///
    /// `ponytail:` only the fence of a knot is saved: a leash that a player holds is gone
    /// after a crash. Upgrade path: the holder's UUID, as vanilla keeps it.
    pub leash: Option<EntityId>,
}

impl Entity {
    /// Sets values of its synchronised data, which the next tracking sends.
    pub(crate) fn describe(&mut self, metadata: Vec<Metadata>) {
        for (index, value) in metadata {
            self.metadata.retain(|(i, _)| *i != index);
            self.metadata.push((index, value));
            self.changed.push(index);
            if self.sizes_body(index) {
                self.fit_body();
            }
        }
    }

    /// Only [`super::Tables`] moves it, along with its row.
    pub(super) fn set_world(&mut self, world: &str) {
        world.clone_into(&mut self.world);
    }

    /// The world it is in. [`Entities::move_to`] changes it.
    ///
    /// [`Entities::move_to`]: crate::kernel::entities::Entities::move_to
    pub(crate) fn world(&self) -> &String {
        &self.world
    }

    /// An entity at rest, with the defaults of its type.
    pub(crate) fn new(world: String, uuid: Uuid, kind: EntityKind, position: [f64; 3]) -> Self {
        Self {
            world,
            uuid,
            kind,
            data: 0,
            position,
            rotation: [0.0; 2],
            velocity: [0.0; 3],
            on_ground: false,
            metadata: Vec::new(),
            changed: Vec::new(),
            pushed: false,
            needs_sync: false,
            vehicle: None,
            riders: Vec::new(),
            loose: None,
            shot: None,
            owner: None,
            body: None,
            values: Vec::new(),
            living: kind
                .info()
                .and_then(|k| walker(k.name, position))
                .map(Box::new),
            natural: None,
            bases: BTreeMap::new(),
            modifiers: Modifiers::default(),
            gear: None,
            kept: None,
            head: None,
            steered: false,
            no_ai: false,
            life: Life::default(),
            tame: None,
            attributes: None,
            parents: None,
            parent_colors: None,
            wounds: wounds::Wounds::of(kind.info().map(|k| k.name)),
            lover: None,
            anger: None,
            wants: None,
            turns_away: 0,
            throws_back: Default::default(),
            breaks_doors: false,
            leash: None,
        }
    }
}
