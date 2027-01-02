//! The byte forms of the rows that `host:entities/read` answers.

use super::records;
use crate::world::{CartRow, CloudRow, LeashEndRow, LeashRow, LooseItemRow, NearMobRow};

records! {
    LooseItemRow { uuid, position, item }
    CartRow { uuid, kind, position, velocity }
    CloudRow { uuid, position, radius, ticks_left, dragon_breath }
    NearMobRow { uuid, kind, position, items }
    LeashEndRow { uuid, kind, position, velocity, yaw, width, height }
    LeashRow { held, holder }
}
