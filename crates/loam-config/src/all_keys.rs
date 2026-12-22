//! Every config key in file order.

use crate::Key;
use crate::keys::INSTANCE_KEYS;

const COUNT: usize = INSTANCE_KEYS.len() + crate::admin::KEYS.len();

const fn joined() -> [Key; COUNT] {
    let mut all = [Key { name: "", doc: "" }; COUNT];
    let mut i = 0;
    while i < COUNT {
        all[i] = if i < INSTANCE_KEYS.len() {
            INSTANCE_KEYS[i]
        } else {
            crate::admin::KEYS[i - INSTANCE_KEYS.len()]
        };
        i += 1;
    }
    all
}

const ALL_KEYS: [Key; COUNT] = joined();

/// Every key, in file order.
pub const KEYS: &[Key] = &ALL_KEYS;
