//! Addresses for a listener that starts later, or stops and starts again.
//!
//! A port that the system handed out for port 0 is free for it to hand out
//! again as soon as nothing listens there, so a test that runs beside can take
//! it. These ports are below the range that the system hands out, and each is
//! reserved with a file lock until the test process ends.

use std::fs::{File, TryLockError};
use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::sync::{Mutex, PoisonError};

/// Below the ports of port 0: from 32768 on Linux, 49152 elsewhere.
const PORTS: std::ops::Range<u16> = 20_000..25_000;

/// The locks of the reserved ports.
static HELD: Mutex<Vec<File>> = Mutex::new(Vec::new());

/// A loopback address that nothing listens on, and that no other test is given
/// as long as this process runs.
pub fn reserved() -> SocketAddr {
    let dir = std::env::temp_dir().join("orewyn-test-ports");
    std::fs::create_dir_all(&dir).unwrap();
    let count = PORTS.end - PORTS.start;
    // Processes that run side by side start looking at different places.
    let first = u16::try_from(std::process::id() % u32::from(count)).unwrap();
    for n in 0..count {
        let port = PORTS.start + (first + n) % count;
        let lock = File::create(dir.join(port.to_string())).unwrap();
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => continue,
            Err(TryLockError::Error(e)) => panic!("locking port {port}: {e}"),
        }
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        // Another program on this machine may listen there.
        if TcpListener::bind(address).is_ok() {
            HELD.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(lock);
            return address;
        }
    }
    panic!("no free port in {PORTS:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_reserved_port_is_never_handed_out_by_the_system() {
    let range = std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range").unwrap();
    let lowest: u16 = range.split_whitespace().next().unwrap().parse().unwrap();
    let (one, two) = (reserved(), reserved());
    assert!(one.port() < lowest && two.port() < lowest, "{one} {two}");
    assert_ne!(one, two);
}
