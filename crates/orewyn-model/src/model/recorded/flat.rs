//! What a replay feeds for one recorded input.

use super::Input;

impl Input {
    /// The inputs that a replay feeds for this one: of [`Input::Taken`] all but the
    /// actions, which its kernel takes at their point.
    #[must_use]
    pub fn flat(&self) -> Vec<&Self> {
        match self {
            Self::Taken { inputs, .. } => {
                let fed = inputs.iter().filter(|i| !matches!(i, Self::Acted(_)));
                fed.flat_map(Self::flat).collect()
            }
            other => vec![other],
        }
    }
}
