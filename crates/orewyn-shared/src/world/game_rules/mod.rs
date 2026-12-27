//! The typed registry of game rules and the values of one world.
//!
//! [`GameRule`] is the registry: each rule has its name, category, type and
//! default. [`BoolRule`] and [`IntRule`] are typed keys, so reading a boolean
//! rule as a number does not compile. [`GameRules`] holds the values, and each
//! change returns a [`RuleChange`] for the caller to hand on as an event.

mod values;

pub use values::{GameRules, RuleChange, RuleError};

/// The group a rule belongs to in vanilla's menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Category {
    /// Chat and command messages.
    Chat,
    /// What drops as items.
    Drops,
    /// Everything else.
    Misc,
    /// Mob behaviour.
    Mobs,
    /// Player behaviour.
    Player,
    /// What spawns.
    Spawning,
    /// What changes by itself.
    Updates,
}

impl Category {
    /// The path of the category's vanilla ID.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Drops => "drops",
            Self::Misc => "misc",
            Self::Mobs => "mobs",
            Self::Player => "player",
            Self::Spawning => "spawning",
            Self::Updates => "updates",
        }
    }
}

/// The value of a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleValue {
    /// A `true` or `false` rule.
    Bool(bool),
    /// A whole-number rule.
    Int(i32),
}

/// The type of a rule, with its default and bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// A `true` or `false` rule.
    Bool {
        /// The value of a new world.
        default: bool,
    },
    /// A whole-number rule.
    Int {
        /// The value of a new world.
        default: i32,
        /// The smallest allowed value.
        min: i32,
        /// The largest allowed value.
        max: i32,
    },
}

/// The typed key of a boolean rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoolRule(GameRule);

/// The typed key of a whole-number rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntRule(GameRule);

impl BoolRule {
    /// The rule in the registry.
    #[must_use]
    pub const fn rule(self) -> GameRule {
        self.0
    }
}

impl IntRule {
    /// The rule in the registry.
    #[must_use]
    pub const fn rule(self) -> GameRule {
        self.0
    }
}

macro_rules! key_type {
    (bool) => {
        BoolRule
    };
    (int) => {
        IntRule
    };
}

macro_rules! kind {
    (bool $default:literal) => {
        RuleKind::Bool { default: $default }
    };
    (int $default:literal, $min:expr, $max:expr) => {
        RuleKind::Int {
            default: $default,
            min: $min,
            max: $max,
        }
    };
}

macro_rules! game_rules {
    ($($variant:ident $key:ident $name:literal $category:ident
       [$type:ident $($spec:tt)*] $($experimental:ident)?;)*) => {
        /// One game rule of vanilla 26.4.1.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum GameRule {
            $(#[doc = concat!("`minecraft:", $name, "`.")] $variant,)*
        }

        impl GameRule {
            /// Every rule, in the order of their IDs.
            pub const ALL: [Self; [$($name),*].len()] = [$(Self::$variant),*];

            /// The ID, such as `minecraft:keep_inventory`.
            #[must_use]
            pub const fn id(self) -> &'static str {
                match self {
                    $(Self::$variant => concat!("minecraft:", $name),)*
                }
            }

            /// The category.
            #[must_use]
            pub const fn category(self) -> Category {
                match self {
                    $(Self::$variant => Category::$category,)*
                }
            }

            /// The type, default and bounds.
            #[must_use]
            pub const fn kind(self) -> RuleKind {
                match self {
                    $(Self::$variant => kind!($type $($spec)*),)*
                }
            }

            /// Whether vanilla has the rule only with an experiment turned on.
            #[must_use]
            pub const fn is_experimental(self) -> bool {
                match self {
                    $(Self::$variant => false $(|| !stringify!($experimental).is_empty())?,)*
                }
            }
        }

        $(
            #[doc = concat!("The key of `minecraft:", $name, "`.")]
            pub const $key: key_type!($type) = BoundKey::$type(GameRule::$variant);
        )*
    };
}

/// Builds a typed key. Only the table calls it, so a key always fits its rule.
struct BoundKey;

impl BoundKey {
    const fn bool(rule: GameRule) -> BoolRule {
        BoolRule(rule)
    }

    const fn int(rule: GameRule) -> IntRule {
        IntRule(rule)
    }
}

mod table;

pub use table::*;

impl GameRule {
    /// The rule with this ID. You can leave out `minecraft:`.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        let path = id.strip_prefix("minecraft:").unwrap_or(id);
        Self::ALL
            .into_iter()
            .find(|r| r.id().strip_prefix("minecraft:") == Some(path))
    }

    /// The value of a new world.
    #[must_use]
    pub const fn default_value(self) -> RuleValue {
        match self.kind() {
            RuleKind::Bool { default } => RuleValue::Bool(default),
            RuleKind::Int { default, .. } => RuleValue::Int(default),
        }
    }
}
