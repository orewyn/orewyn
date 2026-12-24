//! The schema's type grammar: parse a type expression such as
//! `array(option(varint), 16)` into a [`Ty`].

mod parse;
mod prim;

use anyhow::{Context, Result, bail};

pub use prim::Prim;

/// A field type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    /// A primitive with a fixed Rust type and strategy.
    Prim(Prim),
    /// `string(N)`: at most N UTF-16 units.
    String(usize),
    /// `json(N)`: JSON text in a string of at most N UTF-16 units.
    Json(usize),
    /// `bytes(N)`: VarInt-prefixed bytes, at most N.
    Bytes(usize),
    /// `rest(N)`: the remaining bytes of the packet, at most N.
    Rest(usize),
    /// `fixed_bitset(BITS)`.
    FixedBitSet(usize),
    /// `option(T)`: a boolean, then T if true.
    Option(Box<Ty>),
    /// `array(T)` or `array(T, N)`: a VarInt length, then that many T.
    Array(Box<Ty>, usize),
    /// `fixed(T, N)`: exactly N T, no prefix.
    Fixed(Box<Ty>, usize),
    /// `box(T)`: T on the heap, to break type cycles.
    Boxed(Box<Ty>),
    /// `id_or(T)`: a VarInt; 0 means an inline T follows, n means registry ID n - 1.
    IdOr(Box<Ty>),
    /// `or(A, B)`: a boolean; true means A follows, false means B.
    Either(Box<Ty>, Box<Ty>),
    /// `id_set`: a registry tag name or a list of registry IDs.
    IdSet,
    /// `patch(A, B)`: a count of A, a count of B, the A items, the B items.
    Patch(Box<Ty>, Box<Ty>),
    /// `delimited(U)`: a tagged union whose body has a VarInt byte length.
    Delimited(Box<Ty>),
    /// `length_prefixed(T, N)`: T inside a VarInt byte length of at most N.
    LengthPrefixed(Box<Ty>, usize),
    /// `flags` or `flags(REPR)`: presence bits for the `flag` and `if_flag`
    /// fields after it, one byte unless REPR says otherwise. It has no Rust
    /// field: encoding computes it.
    Flags(Prim),
    /// `flag(MASK)`: a boolean stored as bits of the last `flags`.
    Flag(u64),
    /// `if_flag(T, MASK)`: T, present when bits of the last `flags` are set.
    IfFlag(Box<Ty>, u64),
    /// `terminated(T, END)`: key bytes and T values until the byte END.
    Terminated(Box<Ty>, u8, usize),
    /// `chained(T)`: key bytes and T values; a key's high bit says more follow.
    Chained(Box<Ty>, usize),
    /// `masked_array(T)`: one presence byte for every T, a VarInt count, then
    /// the T without their own presence byte. T starts with `flags`.
    MaskedArray(Box<Ty>, usize),
    /// A shared type from `types.toml`.
    Named(String),
}

impl Ty {
    pub fn parse(text: &str) -> Result<Self> {
        let mut p = parse::Parser {
            s: text.as_bytes(),
            i: 0,
        };
        let ty = p.ty().with_context(|| format!("in type {text:?}"))?;
        p.ws();
        if p.i != p.s.len() {
            bail!("unexpected text at {} in type {text:?}", p.i);
        }
        Ok(ty)
    }

    /// The Rust type.
    pub fn rust(&self) -> String {
        match self {
            Self::Prim(p) | Self::Flags(p) => p.rust().to_owned(),
            Self::String(n) => format!("BoundedString<{}>", lit(*n)),
            Self::Json(n) => format!("JsonText<{}>", lit(*n)),
            Self::Bytes(n) => format!("PrefixedBytes<{}>", lit(*n)),
            Self::Rest(n) => format!("RestBytes<{}>", lit(*n)),
            Self::FixedBitSet(bits) => format!("FixedBitSet<{}>", bits.div_ceil(8)),
            Self::Option(t) | Self::IfFlag(t, _) => format!("Option<{}>", t.rust()),
            Self::Array(t, n) => format!("PrefixedVec<{}, {}>", t.rust(), lit(*n)),
            Self::Fixed(t, n) => format!("[{}; {}]", t.rust(), lit(*n)),
            Self::Boxed(t) => format!("Box<{}>", t.rust()),
            Self::IdOr(t) => format!("IdOr<{}>", t.rust()),
            Self::Either(a, b) => format!("Either<{}, {}>", a.rust(), b.rust()),
            Self::IdSet => "IdSet".to_owned(),
            Self::Patch(a, b) => format!("Patch<{}, {}>", a.rust(), b.rust()),
            Self::Delimited(t) => format!("Delimited<{}>", t.rust()),
            Self::LengthPrefixed(t, n) => format!("LengthPrefixed<{}, {}>", t.rust(), lit(*n)),
            Self::Terminated(t, end, n) => format!("Terminated<{}, {end}, {}>", t.rust(), lit(*n)),
            Self::Chained(t, n) => format!("Chained<{}, {}>", t.rust(), lit(*n)),
            Self::MaskedArray(t, n) => format!("MaskedVec<{}, {}>", t.rust(), lit(*n)),
            Self::Flag(_) => "bool".to_owned(),
            Self::Named(n) => n.clone(),
        }
    }

    /// A proptest strategy expression. `d` is the current nesting depth,
    /// used to stop recursive types.
    pub fn strategy(&self) -> String {
        match self {
            Self::Prim(p) | Self::Flags(p) => p.strategy().to_owned(),
            Self::String(n) => format!("arb::bounded_string::<{}>()", lit(*n)),
            Self::Json(n) => format!("arb::json_text::<{}>()", lit(*n)),
            Self::Bytes(n) => format!("arb::prefixed_bytes::<{}>()", lit(*n)),
            Self::Rest(n) => format!("arb::rest_bytes::<{}>()", lit(*n)),
            Self::FixedBitSet(bits) => format!("arb::fixed_bitset::<{}>()", bits.div_ceil(8)),
            Self::Option(t) => {
                format!(
                    "(if d < arb::MAX_DEPTH {{ proptest::option::of({}).boxed() }} else {{ Just(None).boxed() }})",
                    t.strategy()
                )
            }
            Self::Array(t, n) => format!(
                "(if d < arb::MAX_DEPTH {{ arb::prefixed_vec::<_, {n}>({}).boxed() }} else {{ Just(PrefixedVec::empty()).boxed() }})",
                t.strategy(),
                n = lit(*n),
            ),
            Self::Fixed(t, n) => format!("arb::fixed_array::<_, {}>({})", lit(*n), t.strategy()),
            Self::Boxed(t) => format!("{}.prop_map(Box::new)", t.strategy()),
            Self::IdOr(t) => format!("arb::id_or({})", t.strategy()),
            Self::Either(a, b) => format!("arb::either({}, {})", a.strategy(), b.strategy()),
            Self::IdSet => "arb::id_set()".to_owned(),
            Self::Patch(a, b) => format!(
                "(if d < arb::MAX_DEPTH {{ arb::patch({}, {}).boxed() }} else {{ Just(Patch::empty()).boxed() }})",
                a.strategy(),
                b.strategy()
            ),
            Self::Delimited(t) => format!("{}.prop_map(Delimited)", t.strategy()),
            Self::LengthPrefixed(t, _) => format!("{}.prop_map(LengthPrefixed)", t.strategy()),
            Self::Terminated(t, end, n) => format!(
                "(if d < arb::MAX_DEPTH {{ arb::terminated::<_, {end}, {n}>({}).boxed() }} else {{ Just(Terminated::empty()).boxed() }})",
                t.strategy(),
                n = lit(*n),
            ),
            Self::Chained(t, n) => format!("arb::chained::<_, {}>({})", lit(*n), t.strategy()),
            Self::MaskedArray(t, n) => format!(
                "(if d < arb::MAX_DEPTH {{ arb::masked_vec::<_, {n}>({}).boxed() }} else {{ arb::masked_vec_empty::<_, {n}>().boxed() }})",
                t.strategy(),
                n = lit(*n),
            ),
            Self::Flag(_) => "any::<bool>()".to_owned(),
            Self::IfFlag(t, _) => Self::Option(t.clone()).strategy(),
            Self::Named(n) => format!("{n}::strategy_at(d + 1)"),
        }
    }

    /// Named types this type refers to.
    pub fn names(&self, out: &mut Vec<String>) {
        match self {
            Self::Named(n) => out.push(n.clone()),
            Self::Option(t)
            | Self::Array(t, _)
            | Self::Fixed(t, _)
            | Self::Boxed(t)
            | Self::IdOr(t)
            | Self::Delimited(t)
            | Self::LengthPrefixed(t, _)
            | Self::Terminated(t, ..)
            | Self::Chained(t, _)
            | Self::MaskedArray(t, _)
            | Self::IfFlag(t, _) => t.names(out),
            Self::Either(a, b) | Self::Patch(a, b) => {
                a.names(out);
                b.names(out);
            }
            _ => {}
        }
    }
}

/// A number literal with `_` every three digits, as clippy wants.
fn lit(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('_');
        }
        out.push(c);
    }
    out
}
