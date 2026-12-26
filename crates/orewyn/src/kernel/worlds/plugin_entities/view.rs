//! What a plugin reads of one of its entities.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::EntityKey;

/// What plugins read of their entities: a clone costs nothing and shares what did not change.
pub(crate) type EntityViews = imbl::OrdMap<EntityKey, Arc<EntityView>>;

/// What a plugin reads of one of its entities.
#[derive(Debug, Clone, PartialEq)]
pub struct EntityView {
    /// Its type, without `minecraft:`.
    pub kind: String,
    /// Where it is.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// Its components.
    pub components: BTreeMap<String, Vec<u8>>,
    /// What plugins store on it.
    pub values: Vec<u8>,
    /// Its velocity, in blocks a tick.
    pub velocity: [f64; 3],
    /// Whether it stands on a block.
    pub on_ground: bool,
    /// Its health; `None` for a type that has none.
    pub health: Option<f32>,
}
