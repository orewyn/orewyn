//! Blending new terrain with the chunks of an older version, as vanilla's `Blender` does: the
//! old surface heights pull the terrain's offset, old solid and air pull the final density,
//! old biomes reach a little into new chunks, and carvers keep away from old blocks
//! ([ADR i0422](../../../../../docs/adr/i0422-blending-with-old-chunks.md)).

mod blender;
mod carve;
mod data;
mod ground;
mod kept;
mod old;
mod order;
mod reader;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::rc::Rc;

pub use blender::Blender;
pub use old::OldTerrain;

thread_local! {
    /// The blender of the chunk that this thread generates. The blend functions of the density
    /// graph read it, so that the graph stays one for every chunk.
    static CURRENT: RefCell<Option<Rc<Blender>>> = const { RefCell::new(None) };
}

/// The blender that [`with`] set on this thread.
#[must_use]
pub fn current() -> Option<Rc<Blender>> {
    CURRENT.with(|current| current.borrow().clone())
}

/// Runs `f` with `blender` as [`current`], and puts back the one before, also on a panic.
pub fn with<T>(blender: Option<Rc<Blender>>, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Rc<Blender>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CURRENT.with(|current| *current.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(CURRENT.with(|current| current.replace(blender)));
    f()
}
