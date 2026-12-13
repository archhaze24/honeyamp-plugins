//! HTTP request envelopes shared by the bundled plugins.
use serde_json::{Value, json};

pub fn encode(value: &str) -> String {
    const UNRESERVED: &percent_encoding::AsciiSet =
        &percent_encoding::NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');
    percent_encoding::utf8_percent_encode(value, UNRESERVED).to_string()
}

pub fn get(host: &str, path: String, state: Value) -> Value {
    json!({"$call":{"method":"http.get","params":{"host":host,"path":path},"state":state}})
}

pub fn blob(host: &str, path: String, state: Value) -> Value {
    json!({"$call":{"method":"http.blob","params":{"host":host,"path":path},"state":state}})
}
