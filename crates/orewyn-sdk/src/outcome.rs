//! What a handler with no answer of its own may return.

use core::fmt::Display;

use crate::ctx::Ctx;

/// The dispatch of `#[orewyn::handlers]` calls this on what a method returned, so that no
/// error is dropped. Any other type does not compile.
#[diagnostic::on_unimplemented(
    message = "a handler returns `()` or `Result<(), E>` with an `E` that implements `Display`, not `{Self}`"
)]
pub trait Outcome {
    /// Logs the error of the handler method `handler`.
    fn report(self, ctx: &mut Ctx, handler: &str);
}

impl Outcome for () {
    fn report(self, _: &mut Ctx, _: &str) {}
}

impl<E: Display> Outcome for Result<(), E> {
    fn report(self, ctx: &mut Ctx, handler: &str) {
        if let Err(error) = self {
            ctx.warn(crate::__private::format!(
                "the handler `{handler}` returned an error: {error}"
            ));
        }
    }
}
