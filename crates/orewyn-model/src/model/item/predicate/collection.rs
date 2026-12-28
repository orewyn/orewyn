//! The parts that sub-predicates share: ranges and predicates over a list.

use crate::wire::{Nbt, NbtCompound};

/// A number of any tag type, as vanilla's codecs take it.
pub(super) fn number(value: &Nbt) -> Option<f64> {
    Some(match value {
        Nbt::Byte(v) => f64::from(*v),
        Nbt::Short(v) => f64::from(*v),
        Nbt::Int(v) => f64::from(*v),
        #[expect(clippy::cast_precision_loss, reason = "ranges of items are small")]
        Nbt::Long(v) => *v as f64,
        Nbt::Float(v) => f64::from(*v),
        Nbt::Double(v) => *v,
        _ => return None,
    })
}

/// A number that vanilla stores as a byte and reads as unsigned, such as an amplifier.
pub(super) fn unsigned(value: &Nbt) -> Option<f64> {
    match value {
        Nbt::Byte(v) => Some(f64::from(v.cast_unsigned())),
        other => number(other),
    }
}

/// The whole part of a number.
pub(super) fn whole(value: &Nbt) -> Option<i64> {
    #[expect(clippy::cast_possible_truncation, reason = "as Java narrows it")]
    number(value).map(|v| v as i64)
}

/// A range with both ends included; `N` or `{min:a,max:b}`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Range {
    min: f64,
    max: f64,
}

/// A [`Range`] of whole numbers.
pub(super) type Ints = Range;

impl Range {
    pub(super) const ANY: Self = Self {
        min: f64::NEG_INFINITY,
        max: f64::INFINITY,
    };

    pub(super) fn parse(value: &Nbt) -> Result<Self, String> {
        let bad = || "not a number or a range".to_owned();
        let Some(ends) = value.as_compound() else {
            let exact = number(value).ok_or_else(bad)?;
            return Ok(Self {
                min: exact,
                max: exact,
            });
        };
        let end = |key, or| ends.get(key).map_or(Some(or), number).ok_or_else(bad);
        let range = Self {
            min: end("min", Self::ANY.min)?,
            max: end("max", Self::ANY.max)?,
        };
        if range.min > range.max {
            return Err("the range's min is higher than its max".to_owned());
        }
        Ok(range)
    }

    /// The range under `key`, or any number where there is none.
    pub(super) fn field(of: &NbtCompound, key: &str) -> Result<Self, String> {
        of.get(key).map_or(Ok(Self::ANY), Self::parse)
    }

    pub(super) fn holds_number(&self, value: f64) -> bool {
        value >= self.min && value <= self.max
    }

    pub(super) fn holds(&self, value: i64) -> bool {
        #[expect(clippy::cast_precision_loss, reason = "counts and levels are small")]
        self.holds_number(value as f64)
    }
}

/// `{contains:[p], count:[{test:p, count:range}], size:range}` over a list.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Collection<P> {
    contains: Vec<P>,
    counts: Vec<(P, Range)>,
    size: Option<Range>,
}

/// The list under `key`, or an empty one.
pub(super) fn list<'a>(of: &'a NbtCompound, key: &str) -> Result<&'a [Nbt], String> {
    match of.get(key) {
        None => Ok(&[]),
        Some(Nbt::List(list)) => Ok(list.items()),
        Some(_) => Err(format!("`{key}` is a list")),
    }
}

/// `value` as a compound.
pub(super) fn compound(value: &Nbt) -> Result<&NbtCompound, String> {
    value
        .as_compound()
        .ok_or_else(|| "a compound is expected".to_owned())
}

impl<P> Collection<P> {
    pub(super) fn parse(
        value: &Nbt,
        element: &dyn Fn(&Nbt) -> Result<P, String>,
    ) -> Result<Self, String> {
        let of = compound(value)?;
        let contains = list(of, "contains")?.iter().map(element);
        let counts = list(of, "count")?.iter().map(|entry| {
            let entry = compound(entry)?;
            let test = entry.get("test").ok_or("a count needs a `test`")?;
            let count = entry.get("count").ok_or("a count needs a `count`")?;
            Ok::<_, String>((element(test)?, Range::parse(count)?))
        });
        Ok(Self {
            contains: contains.collect::<Result<_, _>>()?,
            counts: counts.collect::<Result<_, _>>()?,
            size: of.get("size").map(Range::parse).transpose()?,
        })
    }

    /// One predicate of `contains` needs one element; more predicates each need one, and an
    /// element can serve several of them, as in vanilla.
    pub(super) fn holds<T>(&self, items: &[T], test: &dyn Fn(&P, &T) -> bool) -> bool {
        let found = |p: &P| items.iter().any(|item| test(p, item));
        let counted = |(p, range): &(P, Range)| {
            let n = items.iter().filter(|item| test(p, item)).count();
            range.holds(i64::try_from(n).unwrap_or(i64::MAX))
        };
        self.contains.iter().all(found)
            && self.counts.iter().all(counted)
            && self
                .size
                .is_none_or(|s| s.holds(i64::try_from(items.len()).unwrap_or(i64::MAX)))
    }
}
