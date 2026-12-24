//! Prints the names of the clientbound play packets of a capture, after the
//! `Login` packet, so a person can read the order of a world change.
//!
//! Usage: `dump_capture <capture file>`

#![allow(clippy::print_stdout, reason = "the output is the point")]

use std::error::Error;
use std::path::PathBuf;

use orewyn::protocol::generated::play::Clientbound;
use orewyn::tools::testclient::read_capture;

fn main() -> Result<(), Box<dyn Error>> {
    let path = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("usage: dump_capture <file>")?,
    );
    for frame in read_capture(&path)? {
        if format!("{:?}", frame.state) != "Play" {
            continue;
        }
        let mut body = frame.payload.as_slice();
        let Ok(id) = orewyn::protocol::read_varint(&mut body) else {
            continue;
        };
        match Clientbound::decode(id, body) {
            Ok(Clientbound::GameEvent(e)) => println!("game_event {}", e.event),
            Ok(Clientbound::Respawn(r)) => {
                println!(
                    "respawn to {} as {:?}",
                    r.spawn.dimension, r.spawn.game_type
                );
            }
            Ok(p) => println!("{}", p.name()),
            Err(e) => println!("packet {id}: {e}"),
        }
    }
    Ok(())
}
