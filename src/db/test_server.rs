//! Spawns a throwaway `surreal` server on a free port. Never touches port 8420.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::test_ports::reserve_port;

const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_START_ATTEMPTS: usize = 3;
const HEALTH_IO_TIMEOUT: Duration = Duration::from_secs(1);
const HEALTH_POLL_INTERVAL: Duration = Duration::from_millis(100);

pub struct TestServer {
    child: Child,
    port: u16,
}

impl TestServer {
    pub fn start(username: &str, password: &str) -> Self {
        Self::start_on_ports(username, password, reserve_port)
    }

    /// Spawns `surreal` on ports from `next_port` (a seam: a test can hand in a taken
    /// port). Up to MAX_START_ATTEMPTS spawns when it exits early; panics after that,
    /// or when a running server is not healthy within STARTUP_TIMEOUT.
    fn start_on_ports(username: &str, password: &str, mut next_port: impl FnMut() -> u16) -> Self {
        let mut ports_tried: Vec<u16> = Vec::new();
        for _ in 0..MAX_START_ATTEMPTS {
            let port: u16 = next_port();
            ports_tried.push(port);
            let mut server: Self = Self::spawn(username, password, port);
            if server.wait_until_healthy() == Startup::Healthy {
                return server;
            }
        }
        panic!(
            "surreal exited on every start attempt; ports tried: {ports_tried:?} (stderr suppressed; run `surreal start` by hand to see why)"
        );
    }

    fn spawn(username: &str, password: &str, port: u16) -> Self {
        let child: Child = Command::new("surreal")
            .args(["start", "--bind", &format!("127.0.0.1:{port}")])
            .args(["-u", username, "-p", password, "memory"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("`surreal` must be on PATH to run the database tests (see README)");
        Self { child, port }
    }

    pub fn endpoint(&self) -> String {
        format!("ws://127.0.0.1:{}", self.port)
    }

    /// A port nothing listens on.
    pub fn unused_endpoint() -> String {
        format!("ws://127.0.0.1:{}", reserve_port())
    }

    fn wait_until_healthy(&mut self) -> Startup {
        let deadline: Instant = Instant::now() + STARTUP_TIMEOUT;
        while Instant::now() < deadline {
            if health_check_returns_ok(self.port) {
                return Startup::Healthy;
            }
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return Startup::Exited;
            }
            std::thread::sleep(HEALTH_POLL_INTERVAL);
        }
        panic!(
            "surreal did not become healthy on port {} in time",
            self.port
        );
    }
}

#[derive(PartialEq)]
enum Startup {
    Healthy,
    Exited,
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn health_check_returns_ok(port: u16) -> bool {
    let Ok(mut stream) = TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        HEALTH_IO_TIMEOUT,
    ) else {
        return false;
    };
    // A holder that accepts but never answers must not hang the poll.
    let timeouts_set: bool = stream.set_read_timeout(Some(HEALTH_IO_TIMEOUT)).is_ok()
        && stream.set_write_timeout(Some(HEALTH_IO_TIMEOUT)).is_ok();
    if !timeouts_set {
        return false;
    }
    let request = "GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n";
    let mut response = String::new();
    let exchanged: bool = stream.write_all(request.as_bytes()).is_ok()
        && stream.read_to_string(&mut response).is_ok();
    exchanged && (response.starts_with("HTTP/1.0 200") || response.starts_with("HTTP/1.1 200"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_ports::bind_listener;

    #[test]
    fn start_moves_to_a_new_port_when_the_first_is_taken() {
        let holder: TcpListener = bind_listener();
        let taken: u16 = holder.local_addr().expect("address").port();
        let mut offered: Vec<u16> = vec![taken];
        let server: TestServer =
            TestServer::start_on_ports("root", "root", || match offered.pop() {
                Some(port) => port,
                None => reserve_port(),
            });
        assert_ne!(server.port, taken);
        assert!(health_check_returns_ok(server.port));
    }
}
