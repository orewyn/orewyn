//! Helpers for the generated code: reading arguments and results out of
//! dynamic values.

use std::vec::IntoIter;

use crate::plugin::contracts::error::ContractError;
use crate::plugin::contracts::value::{Handle, Value};

/// The arguments of one dynamic call, read one at a time in order.
pub(crate) struct Args {
    function: &'static str,
    values: IntoIter<Value>,
    index: usize,
}

impl Args {
    pub(crate) fn new(function: &'static str, values: Vec<Value>) -> Self {
        Self {
            function,
            values: values.into_iter(),
            index: 0,
        }
    }

    fn next(&mut self, want: &str) -> Result<Value, ContractError> {
        let at = self.index;
        self.index += 1;
        self.values.next().ok_or_else(|| {
            ContractError::BadCall(format!(
                "{}: argument {at} ({want}) is missing",
                self.function
            ))
        })
    }

    fn wrong(&self, want: &str, got: &Value) -> ContractError {
        ContractError::BadCall(format!(
            "{}: argument {} should be {want}, not {got:?}",
            self.function,
            self.index.saturating_sub(1)
        ))
    }

    /// No more arguments may follow.
    pub(crate) fn done(self) -> Result<(), ContractError> {
        if self.values.len() == 0 {
            Ok(())
        } else {
            Err(ContractError::BadCall(format!(
                "{}: too many arguments",
                self.function
            )))
        }
    }
}

macro_rules! accessors {
    ($($name:ident: $ty:ty = $variant:ident, $want:literal;)*) => {
        #[allow(dead_code, reason = "each contract reads some of the accessors")]
        impl Args {
            $(
                pub(crate) fn $name(&mut self) -> Result<$ty, ContractError> {
                    match self.next($want)? {
                        Value::$variant(v) => Ok(v),
                        other => Err(self.wrong($want, &other)),
                    }
                }
            )*
        }
        $(impl From<$ty> for Value {
            fn from(v: $ty) -> Self { Value::$variant(v) }
        })*
        $(impl FromValue for $ty {
            fn from_value(v: Value) -> Option<Self> {
                match v { Value::$variant(x) => Some(x), _ => None }
            }
        })*
    };
}

accessors! {
    boolean: bool = Bool, "a bool";
    u8: u8 = U8, "a u8";
    u16: u16 = U16, "a u16";
    u32: u32 = U32, "a u32";
    u64: u64 = U64, "a u64";
    s32: i32 = S32, "an s32";
    s64: i64 = S64, "an s64";
    string: String = Str, "a string";
    bytes: Vec<u8> = Bytes, "a list<u8>";
    handle: Handle = Handle, "a handle";
}

impl From<()> for Value {
    fn from((): ()) -> Self {
        Self::Unit
    }
}

/// A type that a dynamic result can hold.
pub(crate) trait FromValue: Sized {
    fn from_value(v: Value) -> Option<Self>;
}

impl FromValue for () {
    fn from_value(v: Value) -> Option<Self> {
        matches!(v, Value::Unit).then_some(())
    }
}

/// The typed result of a dynamic call.
#[allow(
    clippy::needless_pass_by_value,
    reason = "callers hand over the value they received"
)]
pub(crate) fn from_value<T: FromValue>(v: Value) -> Result<T, ContractError> {
    T::from_value(v.clone())
        .ok_or_else(|| ContractError::BadCall(format!("the provider returned {v:?}")))
}
