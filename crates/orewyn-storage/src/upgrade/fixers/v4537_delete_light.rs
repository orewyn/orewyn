//! 4537: all light is computed again.

use super::light;
use crate::storage::upgrade::fixer::Fixer;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(light::delete),
    ..Fixer::new(4537, "delete light again")
};
