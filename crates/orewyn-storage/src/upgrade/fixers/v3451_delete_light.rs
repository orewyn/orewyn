//! 3451: all light is computed again.

use super::light;
use crate::upgrade::fixer::Fixer;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(light::delete),
    ..Fixer::new(3451, "delete light")
};
