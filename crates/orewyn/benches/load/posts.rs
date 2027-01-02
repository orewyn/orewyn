//! What one action that a plugin hears costs between two ticks, as the players online grow:
//! the intake that applies it and posts its event.

use std::time::{Duration, Instant};

use orewyn::model::{Acted, ClientAction, Fed, Input, Movement};

use crate::common::{step, temp};
use crate::{APART, LOADS, WARM_UP, host_of, join, package, uuid};

const ACTIONS: usize = 2_000;

/// Moves one player at a time and returns the median time of the intake of one move.
fn median(players: usize) -> Duration {
    let dir = temp("posts");
    let mut h = host_of(&dir, package(&LOADS[2].plugin));
    let mut queues = join(&h, players);
    for _ in 0..WARM_UP {
        step(&mut h);
    }
    let mut took = Vec::with_capacity(ACTIONS);
    for n in 0..ACTIONS {
        let i = n % players;
        let to = Movement {
            position: Some([(n % 1_000) as f64 * 0.001, 64.0, i as f64 * APART]),
            rotation: None,
            on_ground: true,
            horizontal_collision: false,
        };
        let action = Acted::new(uuid(i), ClientAction::Move(to)).unwrap();
        let _ = h.link.feed(Input::Acted(action));
        let start = Instant::now();
        h.stepper.take_in();
        took.push(start.elapsed());
        // The commands leave the queues, and a tick now and then keeps the moves legal.
        if let Fed::Commands(commands) = &mut queues[i] {
            while commands.try_recv().is_ok() {}
        }
        if n % players == players - 1 {
            step(&mut h);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    took.sort();
    took[ACTIONS / 2]
}

pub fn rows() {
    println!("one move that a plugin reacts to, between two ticks:");
    for players in [1_usize, 50, 200] {
        let took = median(players).as_nanos() as f64 / 1e3;
        println!("  {players:>3} players online {took:>8.1} us");
    }
}
