//! Row arrays that a thread keeps from one chunk to the next.
//!
//! Lighting a chunk needs some twenty arrays with one word for each row of the grid, and uses
//! a small part of most of them. Allocating and clearing them cost more than the light itself.
//! A thread keeps them instead, and whoever gives one back clears the rows that it wrote.

use std::cell::RefCell;
use std::ops::Range;

/// The most arrays that a thread keeps: the masks of a grid, one layer of light that spreads
/// and the sky sources are in use at the same time.
const KEEP: usize = 16;

thread_local! {
    static POOL: RefCell<Vec<Vec<u64>>> = const { RefCell::new(Vec::new()) };
}

/// An array of `len` words, all zero.
pub fn take(len: usize) -> Vec<u64> {
    let kept = POOL.try_with(|p| p.borrow_mut().pop()).ok().flatten();
    let mut words = kept.unwrap_or_default();
    words.resize(len, 0);
    words
}

/// Gives an array back. Only the words of `dirty` may hold anything but zero.
pub fn give(mut words: Vec<u64>, dirty: Range<usize>) {
    let end = dirty.end.min(words.len());
    words[dirty.start.min(end)..end].fill(0);
    debug_assert!(
        words.iter().all(|w| *w == 0),
        "an array came back with words outside its dirty range"
    );
    // A thread that is ending has no pool any more: the array is freed.
    let _ = POOL.try_with(|p| {
        let mut pool = p.borrow_mut();
        if pool.len() < KEEP {
            pool.push(words);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_array_that_comes_back_is_zero_at_any_length() {
        let mut words = take(100);
        words[40] = 7;
        words[99] = 9;
        give(words, 40..100);
        assert!(take(300).iter().all(|w| *w == 0));
    }
}
