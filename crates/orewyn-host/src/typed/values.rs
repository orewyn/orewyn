//! The kinds of value that a typed call carries: how each is checked against a WIT type, turned
//! into a contract value, and borrowed from one.

use crate::plugin::contracts::{Handle, Value};
use wasmtime::component::{ComponentNamedList, ComponentType, Lift, Lower, Type};

use crate::plugin::host::bindings::host::types::handles::WorldHandle;

/// One kind of parameter or of `ok` value.
pub(crate) trait Kind: 'static {
    /// What Wasmtime lifts out of the guest.
    type Owned: ComponentType + Lift + Lower + Send + Sync + 'static;
    /// What Wasmtime lowers into the guest, borrowed from a contract value.
    type Borrowed<'a>: ComponentType + Lower + Send + Sync;

    /// Whether a WIT type is this kind.
    fn fits(ty: &Type) -> bool;
    /// The contract value.
    fn value(owned: Self::Owned) -> Value;
    /// The value, when it is this kind. Nothing is copied.
    fn borrow(value: &Value) -> Option<Self::Borrowed<'_>>;
    /// The value, when it is this kind.
    fn owned(value: Value) -> Option<Self::Owned>;
}

/// A kind whose Rust type is the same owned and borrowed.
macro_rules! scalar {
    ($($name:ident: $ty:ty = $variant:ident;)*) => {$(
        pub(crate) struct $name;

        impl Kind for $name {
            type Owned = $ty;
            type Borrowed<'a> = $ty;

            fn fits(ty: &Type) -> bool {
                matches!(ty, Type::$variant)
            }
            fn value(owned: $ty) -> Value {
                Value::$variant(owned)
            }
            fn borrow(value: &Value) -> Option<$ty> {
                match value {
                    Value::$variant(v) => Some(*v),
                    _ => None,
                }
            }
            fn owned(value: Value) -> Option<$ty> {
                Self::borrow(&value)
            }
        }
    )*};
}

scalar! {
    Flag: bool = Bool;
    Byte: u8 = U8;
    Uint: u32 = U32;
    Ulong: u64 = U64;
    Int: i32 = S32;
}

pub(crate) struct Str;

impl Kind for Str {
    type Owned = String;
    type Borrowed<'a> = &'a str;

    fn fits(ty: &Type) -> bool {
        matches!(ty, Type::String)
    }
    fn value(owned: String) -> Value {
        Value::Str(owned)
    }
    fn borrow(value: &Value) -> Option<&str> {
        match value {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    // twin: the same pattern, on a value that is owned here and borrowed above
    fn owned(value: Value) -> Option<String> {
        match value {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
}

/// `list<u8>`.
pub(crate) struct Bytes;

impl Kind for Bytes {
    type Owned = Vec<u8>;
    type Borrowed<'a> = &'a [u8];

    fn fits(ty: &Type) -> bool {
        matches!(ty, Type::List(list) if matches!(list.ty(), Type::U8))
    }
    fn value(owned: Vec<u8>) -> Value {
        Value::Bytes(owned)
    }
    fn borrow(value: &Value) -> Option<&[u8]> {
        match value {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }
    // twin: the same pattern, on a value that is owned here and borrowed above
    fn owned(value: Value) -> Option<Vec<u8>> {
        match value {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }
}

/// A host handle: the record of a slot and a generation.
pub(crate) struct Id;

impl Kind for Id {
    type Owned = WorldHandle;
    type Borrowed<'a> = WorldHandle;

    fn fits(ty: &Type) -> bool {
        let Type::Record(record) = ty else {
            return false;
        };
        let mut fields = record.fields();
        ["slot", "generation"].iter().all(|name| {
            fields
                .next()
                .is_some_and(|f| f.name == *name && matches!(f.ty, Type::U32))
        }) && fields.next().is_none()
    }
    fn value(h: WorldHandle) -> Value {
        Value::Handle(Handle {
            slot: h.slot,
            generation: h.generation,
        })
    }
    fn borrow(value: &Value) -> Option<WorldHandle> {
        match value {
            Value::Handle(h) => Some(WorldHandle {
                slot: h.slot,
                generation: h.generation,
            }),
            _ => None,
        }
    }
    fn owned(value: Value) -> Option<WorldHandle> {
        Self::borrow(&value)
    }
}

/// The `ok` side of the `result<_, string>` that a function returns.
pub(crate) trait Reply: 'static {
    /// The Rust type of the `ok` side.
    type Ok: ComponentType + Lift + Lower + Send + Sync + 'static;

    /// Whether the `ok` type of a WIT result is this one.
    fn fits(ok: Option<&Type>) -> bool;
    /// The contract value.
    fn value(ok: Self::Ok) -> Value;
    /// The `ok` value, when the contract value is this one.
    fn ok(value: Value) -> Option<Self::Ok>;
}

/// `result<_, string>`.
pub(crate) struct Nothing;

impl Reply for Nothing {
    type Ok = ();

    fn fits(ok: Option<&Type>) -> bool {
        ok.is_none()
    }
    fn value((): ()) -> Value {
        Value::Unit
    }
    fn ok(_: Value) -> Option<()> {
        // A function with no `ok` type drops what it is given.
        Some(())
    }
}

impl<K: Kind> Reply for K {
    type Ok = K::Owned;

    fn fits(ok: Option<&Type>) -> bool {
        ok.is_some_and(<K as Kind>::fits)
    }
    fn value(ok: K::Owned) -> Value {
        <K as Kind>::value(ok)
    }
    fn ok(value: Value) -> Option<K::Owned> {
        K::owned(value)
    }
}

/// The parameters of a function: a tuple of kinds.
pub(crate) trait Params: 'static {
    /// The lifted parameters.
    type Owned: ComponentNamedList + Lift + Send + Sync + 'static;
    /// The parameters to lower.
    type Borrowed<'a>: ComponentNamedList + Lower + Send + Sync;
    /// The contract values, on the stack.
    type Values: AsRef<[Value]>;

    /// Whether the parameter types of a function are these.
    fn fits(types: &[Type]) -> bool;
    /// The contract values.
    fn values(owned: Self::Owned) -> Self::Values;
    /// The parameters, when the values are these kinds.
    fn borrow(values: &[Value]) -> Option<Self::Borrowed<'_>>;
}

macro_rules! params {
    ($($kind:ident $value:ident),*) => {
        impl<$($kind: Kind),*> Params for ($($kind,)*) {
            type Owned = ($($kind::Owned,)*);
            type Borrowed<'a> = ($($kind::Borrowed<'a>,)*);
            type Values = [Value; <[&str]>::len(&[$(stringify!($kind)),*])];

            fn fits(types: &[Type]) -> bool {
                match types {
                    [$($value),*] => true $(&& <$kind as Kind>::fits($value))*,
                    _ => false,
                }
            }
            fn values(($($value,)*): Self::Owned) -> Self::Values {
                [$(<$kind as Kind>::value($value)),*]
            }
            fn borrow(values: &[Value]) -> Option<Self::Borrowed<'_>> {
                match values {
                    [$($value),*] => Some(($($kind::borrow($value)?,)*)),
                    _ => None,
                }
            }
        }
    };
}

params!();
params!(A a);
params!(A a, B b);
params!(A a, B b, C c);
params!(A a, B b, C c, D d);
params!(A a, B b, C c, D d, E e);
