//! Turns text into vectors with Ollama. HTTP lives in `ollama`, the only module that
//! imports `reqwest`.

pub mod ollama;
#[cfg(test)]
pub mod stub_server;
