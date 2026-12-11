//! Test-only port registry: no port is handed out twice in one test run.
//!
//! Ports come from a fixed range below the OS range for outgoing connections, so no
//! client socket (ours or another program's) can hold one. Binding port 0 would not
//! give that: it draws from the same range as client sockets.

use std::net::TcpListener;
use std::sync::{Mutex, MutexGuard};

const LOW_PORT_START: u16 = 20_000;
const LOW_PORT_END: u16 = 32_767;
const PORT_COUNT: u32 = (LOW_PORT_END - LOW_PORT_START) as u32 + 1;
const MAX_BIND_TRIES: usize = 10_000;
// Prime and coprime with PORT_COUNT (2^5 * 3 * 7 * 19), so process ids less than
// PORT_COUNT apart start at different offsets.
const PROCESS_OFFSET_STRIDE: u32 = 997;

struct Registry {
    start_offset: u32,
    handed_out_count: u32,
}

static REGISTRY: Mutex<Option<Registry>> = Mutex::new(None);

/// A port nothing listens on. The socket is released before returning.
pub fn reserve_port() -> u16 {
    bind_listener().local_addr().expect("local address").port()
}

/// A listener on a fresh loopback port, for sockets a test keeps open.
pub fn bind_listener() -> TcpListener {
    for _ in 0..MAX_BIND_TRIES {
        let port: u16 = next_unhanded_port();
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
            return listener;
        }
    }
    panic!("no free port in {LOW_PORT_START}..={LOW_PORT_END} after {MAX_BIND_TRIES} tries");
}

fn next_unhanded_port() -> u16 {
    // A panicking test must not poison the registry for the other tests.
    let mut guard: MutexGuard<Option<Registry>> = REGISTRY
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let registry: &mut Registry = guard.get_or_insert_with(|| Registry {
        start_offset: std::process::id().wrapping_mul(PROCESS_OFFSET_STRIDE) % PORT_COUNT,
        handed_out_count: 0,
    });
    let port: Option<u16> = port_at(registry.start_offset, registry.handed_out_count);
    registry.handed_out_count += 1;
    // Past PORT_COUNT the walk would wrap and reuse ports, so stop instead.
    port.unwrap_or_else(|| {
        panic!("all ports in {LOW_PORT_START}..={LOW_PORT_END} were already handed out")
    })
}

/// The port for the `handed_out_count`-th hand-out; `None` once the range is used up.
fn port_at(start_offset: u32, handed_out_count: u32) -> Option<u16> {
    if handed_out_count >= PORT_COUNT {
        return None;
    }
    let offset: u32 = (start_offset + handed_out_count) % PORT_COUNT;
    Some(LOW_PORT_START + offset as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const MIXED_CALLS: usize = 2_000;
    const RESERVED_PORT_SAMPLE: usize = 200;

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

    fn ephemeral_range_start() -> u16 {
        let text: String =
            std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range").expect("port range");
        text.split_whitespace()
            .next()
            .expect("low bound")
            .parse()
            .expect("number")
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn handed_out_ports_lie_below_the_os_ephemeral_range() {
        let ephemeral_start: u16 = ephemeral_range_start();
        assert!(
            LOW_PORT_END < ephemeral_start,
            "range constants overlap the OS range"
        );
        let ports: Vec<u16> = (0..RESERVED_PORT_SAMPLE).map(|_| reserve_port()).collect();
        let kept: TcpListener = bind_listener();
        let all: Vec<u16> = ports
            .iter()
            .copied()
            .chain([kept.local_addr().expect("address").port()])
            .collect();
        for port in all {
            assert!(port < ephemeral_start, "port {port} is in the OS range");
        }
    }

    #[test]
    fn the_range_is_walked_once_then_refused() {
        let start_offset: u32 = PORT_COUNT - 1;
        assert_eq!(port_at(start_offset, 0), Some(LOW_PORT_END));
        assert_eq!(port_at(start_offset, 1), Some(LOW_PORT_START));
        assert_eq!(
            port_at(start_offset, PORT_COUNT - 1),
            Some(LOW_PORT_END - 1)
        );
        assert_eq!(port_at(start_offset, PORT_COUNT), None);
    }
}
