//! The two names that every event carries. Both are shared, so that an event and its copies
//! allocate for neither.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::sync::Arc;

/// The type of an event: a static name for a host event, which costs nothing to carry.
pub type EventName = Cow<'static, str>;

/// The name of the world of an event, or empty.
pub type WorldName = Arc<str>;

/// One shared copy of each world name that an event has carried. It holds as many names as
/// there are worlds.
#[derive(Debug, Default)]
pub(crate) struct WorldNames(BTreeSet<WorldName>);

impl WorldNames {
    /// The shared copy of `name`.
    pub(crate) fn share(&mut self, name: &str) -> WorldName {
        if let Some(shared) = self.0.get(name) {
            return Arc::clone(shared);
        }
        let shared = WorldName::from(name);
        self.0.insert(Arc::clone(&shared));
        shared
    }
}

/// The name of a world where no [`WorldNames`] is at hand. An empty name allocates nothing.
pub(crate) fn world_name(name: &str) -> WorldName {
    if name.is_empty() {
        WorldName::default()
    } else {
        WorldName::from(name)
    }
}
