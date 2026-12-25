//! Provides `test:well/api`: ten litres that every game instance draws from.
#![no_std]

extern crate alloc;

use alloc::format;

use orewyn::prelude::*;

const FULL: u32 = 10;

#[orewyn::plugin]
struct Well {
    drawn: u32,
}

#[orewyn::handlers]
impl Well {}

#[orewyn::provides("test:well/api@1.0")]
impl Well {
    fn draw(&mut self, litres: u32) -> Result<u32, String> {
        let left = FULL - self.drawn;
        let after = left.checked_sub(litres);
        let after = after.ok_or_else(|| format!("only {left} litres left"))?;
        self.drawn = FULL - after;
        Ok(after)
    }

    fn greet(
        &mut self,
        who: orewyn::world::host::types::handles::PlayerHandle,
    ) -> Result<String, String> {
        Ok(format!("{}", who.slot))
    }
}
