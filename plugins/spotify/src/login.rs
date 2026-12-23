use crate::connect::{self, Result};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::TcpListener,
    time::{Duration, Instant},
};

const ADDRESS: &str = "127.0.0.1:43687";
const REDIRECT: &str = "http://127.0.0.1:43687/callback";
const FAILED: &str = "Sign-in cancelled or invalid callback.";

fn nonce() -> Result<String> {
    let mut random = [0; 32];
    getrandom::fill(&mut random).map_err(|_| "No secure randomness available.")?;
    Ok(B64.encode(random))
}

fn callback(line: &str, state: &str) -> Result<String> {
    let query =
        line.trim_end().strip_prefix("GET /callback?").and_then(|v| v.strip_suffix(" HTTP/1.1")).ok_or(FAILED)?;
    let mut code = None;
    let mut matched = false;
    for (key, value) in form_urlencoded::parse(query.as_bytes()) {
        match key.as_ref() {
            "state" if !matched && value == state => matched = true,
            "code" if code.is_none() && !value.is_empty() => code = Some(value.into_owned()),
            "code" | "state" | "error" => return Err(FAILED),
            _ => (),
        }
    }
    code.filter(|_| matched).ok_or(FAILED)
}

pub fn open(url: &str) -> Result<()> {
    #[cfg(target_os = "macos")]
    let mut opener = std::process::Command::new("/usr/bin/open");
    #[cfg(target_os = "windows")]
    let mut opener = {
        let mut command = std::process::Command::new("rundll32.exe");
        command.arg("url.dll,FileProtocolHandler");
        command
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mut opener = std::process::Command::new("xdg-open");
    opener.arg(url).status().ok().filter(|s| s.success()).map(|_| ()).ok_or("Could not open the browser.")
}

pub fn login(client: &str) -> Result<()> {
    connect::require_mac()?;
    if client.len() != 32 || !client.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Expected a Spotify client ID.");
    }
    let listener = TcpListener::bind(ADDRESS).map_err(|_| "Callback port 43687 is busy.")?;
    listener.set_nonblocking(true).map_err(|_| FAILED)?;
    let verifier = nonce()?;
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let state = nonce()?;
    let query = form_urlencoded::Serializer::new(String::new())
        .extend_pairs([
            ("client_id", client),
            ("redirect_uri", REDIRECT),
            ("scope", "user-modify-playback-state"),
            ("response_type", "code"),
            ("code_challenge_method", "S256"),
            ("code_challenge", &challenge),
            ("state", &state),
        ])
        .finish();
    open(&format!("https://accounts.spotify.com/authorize?{query}"))?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(180) {
        let (mut stream, _) = match listener.accept() {
            Ok(pair) => pair,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(_) => return Err(FAILED),
        };
        stream.set_read_timeout(Some(Duration::from_secs(2))).map_err(|_| FAILED)?;
        let mut line = String::new();
        BufReader::new((&stream).take(8192)).read_line(&mut line).map_err(|_| FAILED)?;
        let _=stream.write_all(b"HTTP/1.1 200 OK\r\nCache-Control: no-store\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\nClose this tab and check the terminal.");
        drop(stream);
        let code = callback(&line, &state)?;
        connect::exchange(
            client,
            &[
                ("client_id", client),
                ("code", &code),
                ("redirect_uri", REDIRECT),
                ("grant_type", "authorization_code"),
                ("code_verifier", &verifier),
            ],
            None,
        )?;
        return Ok(());
    }
    Err("Sign-in timed out.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn checks_state_and_callback() {
        assert_eq!(callback("GET /callback?code=a%2Bb&state=ok HTTP/1.1\r\n", "ok").unwrap(), "a+b");
        for query in
            ["code=a", "code=a&state=x", "code=a&state=ok&state=x", "state=ok&error=denied", "code=a&code=b&state=ok"]
        {
            assert!(callback(&format!("GET /callback?{query} HTTP/1.1"), "ok").is_err());
        }
        assert_eq!(nonce().unwrap().len(), 43);
    }
}
