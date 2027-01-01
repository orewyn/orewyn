//! A moderator of one handler: it traps on `crash`, censors `meh` where it can and refuses
//! `bad`.

#![no_std]

use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Moderated;

#[orewyn::handlers]
impl Moderated {
    #[orewyn::moderate]
    #[expect(clippy::panic, reason = "a test of a call that fails")]
    fn check(&mut self, _: &mut Ctx, typed: &TypedText) -> Verdict {
        let all = typed.texts.join(" ");
        if all.contains("crash") {
            panic!("a trap in the check")
        }
        if all.contains("bad") {
            return Verdict::refuse(format!("No {:?}", typed.kind));
        }
        if all.contains("meh") {
            return Verdict::Replace(
                typed
                    .texts
                    .iter()
                    .map(|t| t.replace("meh", "***"))
                    .collect(),
            );
        }
        Verdict::Allow
    }
}
