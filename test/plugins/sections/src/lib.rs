//! Provides `test:sections/api`, which the `calls` benchmark times block reads with.
#![no_std]

extern crate alloc;

use alloc::string::{String, ToString};

use orewyn::prelude::*;

#[orewyn::plugin]
struct Sections;

#[orewyn::handlers]
impl Sections {}

#[orewyn::provides("test:sections/api@1.0")]
impl Sections {
    fn read(
        &mut self,
        ctx: &mut Ctx,
        name: String,
        count: u32,
        one_call_each: bool,
    ) -> Result<u32, String> {
        let world = ctx.world(&name).map_err(|e| e.to_string())?;
        let mut solid = 0;
        for i in 0..count {
            let n = i.cast_signed();
            let at = [n & 15, (n >> 8) & 15, (n >> 4) & 15];
            let block = if one_call_each {
                ctx.blocks(world, &[at]).map(|mut b| b.pop().flatten())
            } else {
                ctx.block(world, at)
            };
            let block = block.map_err(|e| e.to_string())?;
            solid += u32::from(block.is_some_and(|b| b.0 != 0));
        }
        Ok(solid)
    }
}
