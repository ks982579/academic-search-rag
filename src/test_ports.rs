//! Test-only port registry: no port is handed out twice in one test run.
//!
//! Binding port 0 and releasing it lets the OS offer the same port again, so a
//! throwaway `surreal` could lose its port to a stub in the same process.

use std::collections::HashSet;
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

const MAX_BIND_TRIES: usize = 10_000;

static HANDED_OUT: Mutex<Option<HashSet<u16>>> = Mutex::new(None);
static REOFFERED: AtomicUsize = AtomicUsize::new(0);

/// A port nothing listens on. The socket is released before returning.
pub fn reserve_port() -> u16 {
    bind_listener().local_addr().expect("local address").port()
}

/// A listener on a fresh loopback port, for sockets a test keeps open.
pub fn bind_listener() -> TcpListener {
    // Rejected listeners stay open until return: a released port is offered again at once.
    let mut rejected: Vec<TcpListener> = Vec::new();
    for _ in 0..MAX_BIND_TRIES {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:0").expect("bind loopback port");
        let port: u16 = listener.local_addr().expect("local address").port();
        if record_if_new(port) {
            return listener;
        }
        REOFFERED.fetch_add(1, Ordering::Relaxed);
        rejected.push(listener);
    }
    panic!("the OS offered only already handed-out ports in {MAX_BIND_TRIES} tries");
}

/// How many times the OS offered a port that was already handed out.
pub fn reoffered_port_count() -> usize {
    REOFFERED.load(Ordering::Relaxed)
}

fn record_if_new(port: u16) -> bool {
    // A panicking test must not poison the registry for the other tests.
    let mut guard: MutexGuard<Option<HashSet<u16>>> = HANDED_OUT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.get_or_insert_with(HashSet::new).insert(port)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const MIXED_CALLS: usize = 2_000;
    const LISTENER_TRIES: usize = 2_000;

    #[test]
    fn ports_handed_out_in_one_run_are_distinct() {
        let mut seen: HashSet<u16> = HashSet::new();
        let mut repeats: Vec<u16> = Vec::new();
        for call in 0..MIXED_CALLS {
            let port: u16 = if call % 2 == 0 {
                reserve_port()
            } else {
                bind_listener().local_addr().expect("address").port()
            };
            if !seen.insert(port) {
                repeats.push(port);
            }
        }
        assert!(
            repeats.is_empty(),
            "{} repeated ports: {repeats:?}",
            repeats.len()
        );
    }

    #[test]
    fn listener_never_gets_a_reserved_port() {
        let reserved: u16 = reserve_port();
        let mut collisions: usize = 0;
        for _ in 0..LISTENER_TRIES {
            let listener: TcpListener = bind_listener();
            if listener.local_addr().expect("address").port() == reserved {
                collisions += 1;
            }
        }
        eprintln!(
            "OS re-offered an already handed-out port {} times",
            reoffered_port_count()
        );
        assert_eq!(collisions, 0, "listener got the reserved port {reserved}");
    }
}
