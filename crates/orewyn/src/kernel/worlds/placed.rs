//! The edits that plugins ask of stands and
//! frames ([ADR-0518](../../../../docs/adr/ADR-0518-plugins-name-placed-entities-by-uuid.md)).

use uuid::Uuid;

use super::{Op, Sender, Worlds};
use crate::kernel::entities::{Act, EntityOp};
use crate::kernel::placed::PlacedEdit;
use crate::plugin::contracts::Handle;

impl Worlds {
    /// Asks to change the stand or frame `uuid` of a world at the end of the tick.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub(crate) fn edit_placed(
        &self,
        by: &Sender<'_>,
        world: Handle,
        uuid: Uuid,
        change: PlacedEdit,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        let op = EntityOp::Placed {
            world,
            uuid,
            change,
        };
        self.push(by, Op::Entity(op))
    }

    /// Asks to act on the player or entity with `uuid` at the end of the tick. A `Place`
    /// goes to the world of `to`, if given.
    ///
    /// # Errors
    ///
    /// A handle that is no world.
    pub(crate) fn act_on(
        &self,
        by: &Sender<'_>,
        uuid: Uuid,
        to: Option<Handle>,
        mut act: Act,
    ) -> Result<(), String> {
        if let (Some(to), Act::Place { world, .. }) = (to, &mut act) {
            *world = Some(self.known(to)?);
        }
        let act = Box::new(act);
        self.push(by, Op::Entity(EntityOp::Act { uuid, act }))
    }
}
