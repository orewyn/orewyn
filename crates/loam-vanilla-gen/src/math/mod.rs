//! Java's maths, bit for bit: `StrictMath` is fdlibm, so a port of fdlibm
//! gives the same result on every machine.

mod fdlibm_log;

pub use fdlibm_log::log;

#[cfg(test)]
mod tests;
