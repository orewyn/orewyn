use std::sync::mpsc::channel;
use std::thread;

use super::*;

const LONG: Duration = Duration::from_secs(20);

fn value(cache: &SharedCache, key: &[u8]) -> Option<Vec<u8>> {
    cache.get(key).map(|v| v.to_vec())
}

#[test]
fn the_value_used_longest_ago_goes_first() {
    let cache = SharedCache::new(1);
    let third = vec![0; 300 << 10];
    for key in [b"a", b"b", b"c"] {
        cache.put(key, third.clone());
    }
    assert!(value(&cache, b"a").is_some(), "a is used again");
    cache.put(b"d", third);
    let held = [b"a", b"b", b"c", b"d"].map(|key| value(&cache, key).is_some());
    assert_eq!(held, [true, false, true, true]);
}

#[test]
fn a_value_larger_than_the_cache_is_not_kept() {
    let cache = SharedCache::new(1);
    cache.put(b"small", vec![1]);
    cache.put(b"large", vec![0; 2 << 20]);
    assert_eq!(value(&cache, b"large"), None);
    assert_eq!(value(&cache, b"small"), Some(vec![1]));
}

#[test]
fn a_claimed_key_is_computed_by_one_holder_and_the_other_gets_it() {
    let cache = Arc::new(SharedCache::new(1));
    assert!(cache.claim(1, b"k"));
    assert!(cache.claim(1, b"k"), "still its own");
    assert!(!cache.claim(2, b"k"));
    let other = Arc::clone(&cache);
    let waiter = thread::spawn(move || other.wait(2, b"k", LONG));
    cache.put(b"k", vec![7]);
    assert_eq!(waiter.join().unwrap().as_deref(), Some(&[7][..]));
    assert!(!cache.claim(2, b"k"), "it is there");
}

#[test]
fn a_released_claim_ends_the_wait() {
    let cache = Arc::new(SharedCache::new(1));
    assert!(cache.claim(1, b"k"));
    let (ready, started) = channel();
    let other = Arc::clone(&cache);
    let waiter = thread::spawn(move || {
        ready.send(()).unwrap();
        other.wait(2, b"k", LONG)
    });
    started.recv().unwrap();
    cache.release(1);
    assert_eq!(waiter.join().unwrap(), None);
    assert!(cache.claim(2, b"k"));
}

#[test]
fn a_wait_that_could_not_end_is_refused() {
    let cache = Arc::new(SharedCache::new(1));
    assert!(cache.claim(1, b"a"));
    assert!(cache.claim(2, b"b"));
    let other = Arc::clone(&cache);
    let first = thread::spawn(move || other.wait(1, b"b", LONG));
    while cache.lock().waiting.is_empty() {
        assert!(!first.is_finished(), "the first wait is a plain one");
        thread::yield_now();
    }
    let started = SystemClock.now();
    assert_eq!(cache.wait(2, b"a", LONG), None);
    assert!(SystemClock.since(started) < LONG);
    cache.put(b"b", vec![2]);
    assert_eq!(first.join().unwrap().as_deref(), Some(&[2][..]));
}

#[test]
fn a_wait_stops_at_its_limit_and_needs_a_claim() {
    let cache = SharedCache::new(1);
    assert_eq!(cache.wait(2, b"k", LONG), None, "nobody computes it");
    assert!(cache.claim(1, b"k"));
    assert_eq!(cache.wait(2, b"k", Duration::from_millis(1)), None);
    assert_eq!(cache.wait(1, b"k", LONG), None, "its own claim");
    assert!(cache.lock().waiting.is_empty());
}
