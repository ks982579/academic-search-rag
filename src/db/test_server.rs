//! Spawns a throwaway `surreal` server on a free port. Never touches port 8420.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const STARTUP_TIMEOUT: Duration = Duration::from_secs(30);
const HEALTH_POLL_INTERVAL: Duration = Duration::from_millis(100);

pub struct TestServer {
    child: Child,
    port: u16,
}

impl TestServer {
    pub fn start(username: &str, password: &str) -> Self {
        let port: u16 = free_port();
        let child: Child = Command::new("surreal")
            .args(["start", "--bind", &format!("127.0.0.1:{port}")])
            .args(["-u", username, "-p", password, "memory"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("`surreal` must be on PATH to run the database tests (see README)");
        let server = Self { child, port };
        server.wait_until_healthy();
        server
    }

    pub fn endpoint(&self) -> String {
        format!("ws://127.0.0.1:{}", self.port)
    }

    /// A port nothing listens on.
    pub fn unused_endpoint() -> String {
        format!("ws://127.0.0.1:{}", free_port())
    }

    fn wait_until_healthy(&self) {
        let deadline: Instant = Instant::now() + STARTUP_TIMEOUT;
        while Instant::now() < deadline {
            if health_check_returns_ok(self.port) {
                return;
            }
            std::thread::sleep(HEALTH_POLL_INTERVAL);
        }
        panic!(
            "surreal did not become healthy on port {} in time",
            self.port
        );
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind a free port");
    listener.local_addr().expect("local address").port()
}

fn health_check_returns_ok(port: u16) -> bool {
    let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) else {
        return false;
    };
    let request = "GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n";
    let mut response = String::new();
    let exchanged: bool = stream.write_all(request.as_bytes()).is_ok()
        && stream.read_to_string(&mut response).is_ok();
    exchanged && (response.starts_with("HTTP/1.0 200") || response.starts_with("HTTP/1.1 200"))
}
