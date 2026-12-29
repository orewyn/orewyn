use std::borrow::Cow;
use std::collections::BTreeMap;

use orewyn_model::wire::Nbt;

use crate::vanilla::progress::Id;

/// What the game knows about an event, as neutral data.
///
/// A record key that is missing means "not known", and a predicate that needs it
/// is undecided. [`Fact::Absent`] means "known to be nothing", such as an empty
/// hand, and a predicate on it is false.
#[derive(Debug, Clone, PartialEq)]
pub enum Fact {
    /// An identifier: a block, item, entity type, biome, recipe and so on.
    Id(Id),
    /// A number.
    Number(f64),
    /// A flag.
    Bool(bool),
    /// Text, such as a block state value.
    Text(Cow<'static, str>),
    /// Several facts of one kind.
    List(Vec<Fact>),
    /// Named facts.
    Record(BTreeMap<Cow<'static, str>, Fact>),
    /// The stored value of an item component.
    Nbt(Nbt),
    /// There is nothing here.
    Absent,
}

impl Fact {
    /// A record of the given fields.
    pub fn record<K: Into<Cow<'static, str>>>(fields: impl IntoIterator<Item = (K, Fact)>) -> Self {
        Self::Record(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    /// This record with one more field. Anything but a record is replaced by one.
    #[must_use]
    pub fn with(self, key: impl Into<Cow<'static, str>>, value: Fact) -> Self {
        let mut map = match self {
            Self::Record(map) => map,
            _ => BTreeMap::new(),
        };
        map.insert(key.into(), value);
        Self::Record(map)
    }

    /// An item stack.
    #[must_use]
    pub fn item(id: Id, count: u32) -> Self {
        Self::record([("id", Self::Id(id)), ("count", Self::Number(count.into()))])
    }

    /// The field `key` of a record.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&Fact> {
        match self {
            Self::Record(map) => map.get(key),
            _ => None,
        }
    }

    /// The fact at the end of a chain of record fields.
    #[must_use]
    pub fn at(&self, path: &[&str]) -> Option<&Fact> {
        path.iter().try_fold(self, |fact, key| fact.get(key))
    }
}
