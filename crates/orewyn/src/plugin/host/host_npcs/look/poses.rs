//! The poses that a look takes, by name.

use crate::model::Pose;

pub(super) const POSES: &[(&str, Pose)] = &[
    ("standing", Pose::Standing),
    ("fall_flying", Pose::FallFlying),
    ("sleeping", Pose::Sleeping),
    ("swimming", Pose::Swimming),
    ("spin_attack", Pose::SpinAttack),
    ("crouching", Pose::Crouching),
    ("long_jumping", Pose::LongJumping),
    ("dying", Pose::Dying),
    ("croaking", Pose::Croaking),
    ("using_tongue", Pose::UsingTongue),
    ("sitting", Pose::Sitting),
    ("roaring", Pose::Roaring),
    ("sniffing", Pose::Sniffing),
    ("emerging", Pose::Emerging),
    ("digging", Pose::Digging),
    ("sliding", Pose::Sliding),
    ("shooting", Pose::Shooting),
    ("inhaling", Pose::Inhaling),
];
