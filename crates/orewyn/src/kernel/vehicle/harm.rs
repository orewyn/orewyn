//! One harm to a boat or a cart (`VehicleEntity.hurtServer`).

use crate::kernel::store::EntityId;

/// One harm to a vehicle.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Harm {
    pub amount: f32,
    /// Fire or an explosion: it lights a TNT cart at the first touch.
    pub ignites: bool,
    /// Who did it; a player in creative takes the vehicle away without its item.
    pub by: Option<EntityId>,
    /// The speed that it adds.
    pub push: [f64; 3],
}

impl Harm {
    /// A blow or a projectile of `by`.
    pub(crate) fn hit(amount: f32, by: Option<EntityId>) -> Self {
        Self {
            amount,
            by,
            ..Self::default()
        }
    }
}
