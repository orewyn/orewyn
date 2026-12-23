use super::*;

const HERE: ChunkPos = ChunkPos { x: 0, z: 0 };
const THERE: ChunkPos = ChunkPos { x: 1, z: 0 };

fn due(x: i32) -> Due {
    Due {
        pos: [x, 0, 0],
        name: "minecraft:stone".to_owned(),
    }
}

fn open() -> TickQueue {
    let mut q = TickQueue::default();
    q.open(HERE, &[], 0);
    q.open(THERE, &[], 0);
    q
}

fn all() -> BTreeSet<ChunkPos> {
    [HERE, THERE].into()
}

fn xs(collected: &Collected) -> Vec<i32> {
    collected.due.iter().map(|d| d.pos[0]).collect()
}

/// Across chunks, priority decides and then the order added, as in vanilla. Within a chunk the
/// tick that was due first runs first, whatever its priority.
#[test]
fn ticks_run_in_vanillas_order() {
    let mut q = open();
    assert!(q.schedule(due(1), 5, TickPriority::Low));
    assert!(q.schedule(due(16), 5, TickPriority::Normal));
    assert!(q.schedule(due(2), 4, TickPriority::ExtremelyLow));
    assert!(q.schedule(due(17), 5, TickPriority::High));
    assert!(q.schedule(due(3), 5, TickPriority::Normal));
    assert!(q.schedule(due(18), 6, TickPriority::ExtremelyHigh));
    // Chunk 0's head is the overdue tick of x=2, so its higher priority ticks wait behind it.
    let taken = q.collect(5, MAX_PER_TICK, &all());
    assert_eq!(xs(&taken), [17, 16, 2, 3, 1]);
    assert!(!taken.left);
    assert_eq!(xs(&q.collect(6, MAX_PER_TICK, &all())), [18]);
}

#[test]
fn a_position_and_name_waits_once() {
    let mut q = open();
    assert!(q.schedule(due(1), 5, TickPriority::Normal));
    assert!(!q.schedule(due(1), 1, TickPriority::High));
    let other = Due {
        name: "minecraft:sand".to_owned(),
        ..due(1)
    };
    assert!(q.schedule(other, 5, TickPriority::Normal));
    assert_eq!(q.collect(5, MAX_PER_TICK, &all()).due.len(), 2);
    assert!(q.schedule(due(1), 9, TickPriority::Normal), "it ran");
}

#[test]
fn what_passes_the_limit_runs_in_the_next_tick() {
    let mut q = open();
    for x in 0..5 {
        q.schedule(due(x), 1, TickPriority::Normal);
    }
    let first = q.collect(1, 3, &all());
    assert_eq!((xs(&first), first.left), (vec![0, 1, 2], true));
    assert_eq!(xs(&q.collect(2, 3, &all())), [3, 4]);
}

#[test]
fn only_active_chunks_tick_and_closed_chunks_take_nothing() {
    let mut q = open();
    q.schedule(due(1), 1, TickPriority::Normal);
    q.schedule(due(16), 1, TickPriority::Normal);
    assert_eq!(xs(&q.collect(9, MAX_PER_TICK, &[HERE].into())), [1]);
    assert!(q.waits(THERE) && !q.waits(HERE));
    q.close(THERE);
    assert!(!q.waits(THERE));
    assert!(!q.schedule(due(16), 1, TickPriority::Normal));
}

/// Delays are counted from the save, and saved ticks run before newer ones of their priority.
#[test]
fn saved_ticks_keep_their_delay_and_order() {
    let mut q = open();
    q.schedule(due(2), 30, TickPriority::Normal);
    q.schedule(due(1), 30, TickPriority::Normal);
    q.schedule(due(3), 8, TickPriority::Normal);
    let saved = q.saved(HERE, 10).unwrap_or_default();
    let delays: Vec<(i32, i32)> = saved.iter().map(|t| (t.pos.x, t.delay)).collect();
    assert_eq!(delays, [(3, -2), (2, 20), (1, 20)]);

    let mut later = TickQueue::default();
    later.open(HERE, &saved, 100);
    later.schedule(due(9), 120, TickPriority::Normal);
    assert_eq!(xs(&later.collect(100, MAX_PER_TICK, &all())), [3]);
    assert_eq!(xs(&later.collect(120, MAX_PER_TICK, &all())), [2, 1, 9]);
}
