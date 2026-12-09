//! Test only: a fake Ollama on a free port that answers canned HTTP replies in order
//! (the last one repeats) and records each request body.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub enum Canned {
    Reply {
        status: u16,
        body: String,
    },
    /// Accepts the request and never answers.
    Silent,
}

impl Canned {
    pub fn reply(status: u16, body: &str) -> Self {
        Self::Reply {
            status,
            body: body.to_string(),
        }
    }
}

struct State {
    canned: Vec<Canned>,
    requests: Vec<String>,
}

pub struct StubOllama {
    pub endpoint: String,
    state: Arc<Mutex<State>>,
}

const SILENT_HOLD: Duration = Duration::from_secs(30);

impl StubOllama {
    pub fn start(canned: Vec<Canned>) -> Self {
        assert!(
            !canned.is_empty(),
            "StubOllama needs at least one canned reply"
        );
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind stub port");
        let endpoint = format!("http://{}", listener.local_addr().expect("stub address"));
        let state = Arc::new(Mutex::new(State {
            canned,
            requests: Vec::new(),
        }));
        let shared = Arc::clone(&state);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let shared = Arc::clone(&shared);
                thread::spawn(move || serve(stream, &shared));
            }
        });
        Self { endpoint, state }
    }

    /// Request bodies received so far, in arrival order.
    pub fn request_bodies(&self) -> Vec<String> {
        self.state.lock().expect("stub state").requests.clone()
    }
}

/// An endpoint nothing listens on: bind a port, then release it.
pub fn unused_endpoint() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind probe port");
    format!("http://{}", listener.local_addr().expect("probe address"))
}

fn serve(stream: TcpStream, state: &Mutex<State>) {
    let Some(body) = read_request_body(&stream) else {
        return;
    };
    let reply = {
        let mut state = state.lock().expect("stub state");
        let position = state.requests.len().min(state.canned.len() - 1);
        state.requests.push(body);
        match &state.canned[position] {
            Canned::Reply { status, body } => Some((*status, body.clone())),
            Canned::Silent => None,
        }
    };
    match reply {
        Some((status, body)) => write_reply(stream, status, &body),
        None => thread::sleep(SILENT_HOLD),
    }
}

fn read_request_body(stream: &TcpStream) -> Option<String> {
    let mut reader = BufReader::new(stream);
    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            content_length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0_u8; content_length];
    reader.read_exact(&mut body).ok()?;
    String::from_utf8(body).ok()
}

fn write_reply(mut stream: TcpStream, status: u16, body: &str) {
    let reply = format!(
        "HTTP/1.1 {status} Stub\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(reply.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "at least one canned reply")]
    fn start_without_replies_fails_clearly() {
        StubOllama::start(Vec::new());
    }
}
