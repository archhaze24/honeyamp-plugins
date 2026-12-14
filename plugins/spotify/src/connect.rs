use serde::{Deserialize, Serialize};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub type Result<T> = std::result::Result<T, &'static str>;
const NETWORK: &str = "Spotify connection failed. Check the device before retrying.";
const LOGIN: &str = "Sign in again with target/release/honeyamp-spotify login CLIENT_ID.";
const INVALID: &str = "Invalid Spotify token response.";
const MAC: &str = "Spotify Connect requires macOS Keychain. Demo browsing works offline.";

#[derive(Serialize, Deserialize)]
pub struct Session {
    client: String,
    access: String,
    refresh: String,
    expires: u64,
}

#[cfg(target_os = "macos")]
mod vault {
    use super::*;
    use security_framework::passwords::*;
    const SERVICE: &str = "com.honeyamp.spotify.connect";
    const ACCOUNT: &str = "personal";
    const LOCKED: &str = "Allow access to the Spotify session in Keychain.";
    pub fn load() -> Result<Session> {
        let bytes =
            get_generic_password(SERVICE, ACCOUNT).map_err(|e| if e.code() == -25300 { LOGIN } else { LOCKED })?;
        serde_json::from_slice(&bytes).map_err(|_| LOGIN)
    }
    pub fn save(session: &Session) -> Result<()> {
        set_generic_password(SERVICE, ACCOUNT, &serde_json::to_vec(session).map_err(|_| INVALID)?).map_err(|_| LOCKED)
    }
    pub fn logout() -> Result<()> {
        match delete_generic_password(SERVICE, ACCOUNT) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == -25300 => Ok(()),
            _ => Err(LOCKED),
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod vault {
    use super::*;
    pub fn load() -> Result<Session> {
        Err(MAC)
    }
    pub fn save(_: &Session) -> Result<()> {
        Err(MAC)
    }
    pub fn logout() -> Result<()> {
        Err(MAC)
    }
}

pub fn require_mac() -> Result<()> {
    if cfg!(target_os = "macos") { Ok(()) } else { Err(MAC) }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_millis(1900)))
        .build()
        .into()
}

fn now() -> Result<u64> {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).map_err(|_| "Check the system clock.")
}

#[derive(Deserialize)]
struct Tokens {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
    token_type: String,
}

fn session(client: &str, body: &str, previous: Option<String>, time: u64) -> Result<Session> {
    let tokens: Tokens = serde_json::from_str(body).map_err(|_| INVALID)?;
    let refresh = tokens.refresh_token.or(previous).ok_or(INVALID)?;
    if !tokens.token_type.eq_ignore_ascii_case("bearer")
        || tokens.expires_in == 0
        || [&refresh, &tokens.access_token].iter().any(|s| s.is_empty() || !s.bytes().all(|c| c.is_ascii_graphic()))
    {
        return Err(INVALID);
    }
    Ok(Session {
        client: client.into(),
        access: tokens.access_token,
        refresh,
        expires: time.checked_add(tokens.expires_in).ok_or(INVALID)?,
    })
}

pub fn exchange(client: &str, fields: &[(&str, &str)], previous: Option<String>) -> Result<Session> {
    let time = now()?;
    let mut response = agent()
        .post("https://accounts.spotify.com/api/token")
        .send_form(fields.iter().copied())
        .map_err(|_| NETWORK)?;
    match response.status().as_u16() {
        200 => (),
        400 | 401 => return Err(LOGIN),
        code => return Err(problem(code)),
    }
    let body = response.body_mut().with_config().limit(65536).read_to_string().map_err(|_| INVALID)?;
    let updated = session(client, &body, previous, time)?;
    vault::save(&updated)?;
    Ok(updated)
}

pub fn problem(status: u16) -> &'static str {
    match status {
        401 => LOGIN,
        403 => "Spotify refused control. Check Premium, app access and device restrictions.",
        404 => "Start playback on a Spotify Connect device first.",
        429 => "Spotify rate limit reached. Wait before trying again.",
        500..=599 => "Spotify is unavailable. Check playback before retrying.",
        _ => "Spotify rejected the command.",
    }
}

pub fn command(action: &str) -> Result<(&'static str, bool)> {
    Ok(match action {
        "play" => ("play", false),
        "pause" => ("pause", false),
        "previous" => ("previous", true),
        "next" => ("next", true),
        "restart" => ("seek?position_ms=0", false),
        "shuffle" => ("shuffle?state=true", false),
        "ordered" => ("shuffle?state=false", false),
        "repeat-off" => ("repeat?state=off", false),
        "repeat-track" => ("repeat?state=track", false),
        "repeat-all" => ("repeat?state=context", false),
        _ => return Err("Unknown Spotify action."),
    })
}

pub fn run(action: &str) -> Result<&'static str> {
    if action == "logout" {
        vault::logout()?;
        return Ok("Spotify Connect session removed.");
    }
    let (path, post) = command(action)?;
    send(path, post, None)
}

fn uri(input: &str) -> Result<String> {
    let error = "Use a Spotify track, album, artist or playlist link.";
    let (kind, id) = if let Some(link) = input.strip_prefix("https://open.spotify.com/") {
        link.split('?').next().and_then(|v| v.split_once('/')).ok_or(error)?
    } else {
        input.strip_prefix("spotify:").and_then(|v| v.split_once(':')).ok_or(error)?
    };
    if !matches!(kind, "track" | "album" | "artist" | "playlist")
        || id.len() != 22
        || !id.bytes().all(|b| b.is_ascii_alphanumeric())
    {
        return Err(error);
    }
    Ok(format!("spotify:{kind}:{id}"))
}

pub fn target(action: &str, input: &str) -> Result<&'static str> {
    if action == "seek" {
        let seconds = input.parse::<u32>().ok().and_then(|s| s.checked_mul(1000)).ok_or("Enter whole seconds.")?;
        return send(&format!("seek?position_ms={seconds}"), false, None);
    }
    let uri = uri(input)?;
    let track = uri.starts_with("spotify:track:");
    match action {
        "queue" if track => send(&format!("queue?uri={}", uri.replace(':', "%3A")), true, None),
        "queue" => Err("Only tracks can be queued."),
        "play" => {
            let body = if track { serde_json::json!({"uris":[uri]}) } else { serde_json::json!({"context_uri":uri}) };
            send("play", false, Some(body.to_string()))
        }
        _ => Err("Unknown Spotify command."),
    }
}

fn send(path: &str, post: bool, body: Option<String>) -> Result<&'static str> {
    let mut s = vault::load()?;
    if s.expires <= now()?.saturating_add(60) {
        s = exchange(
            &s.client,
            &[("client_id", &s.client), ("grant_type", "refresh_token"), ("refresh_token", &s.refresh)],
            Some(s.refresh.clone()),
        )?;
    }
    dispatch(&format!("https://api.spotify.com/v1/me/player/{path}"), post, body, &s.access)
}

fn dispatch(url: &str, post: bool, body: Option<String>, access: &str) -> Result<&'static str> {
    let http = agent();
    let request = if post { http.post(url) } else { http.put(url) };
    let request = request.header("Authorization", format!("Bearer {access}"));
    let response = match body {
        Some(data) => request.header("Content-Type", "application/json").send(data.as_bytes()),
        None => request.send_empty(),
    }
    .map_err(|_| NETWORK)?;
    match response.status().as_u16() {
        200..=299 => Ok("Command sent to Spotify Connect."),
        status => Err(problem(status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_rotation() {
        let mut reply = serde_json::json!({"access_token":"sample","expires_in":3600,"token_type":"Bearer"});
        assert!(session("client", &reply.to_string(), None, 10).is_err());
        let s = session("client", &reply.to_string(), Some("old".into()), 10).unwrap();
        assert_eq!((s.refresh.as_str(), s.expires), ("old", 3610));
        reply["refresh_token"] = "new".into();
        assert_eq!(session("client", &reply.to_string(), Some(s.refresh), 10).unwrap().refresh, "new");
        reply["access_token"] = "bad\nheader".into();
        assert!(session("client", &reply.to_string(), None, 10).is_err());
    }
    #[test]
    fn link_validation() {
        let id = "1234567890123456789012";
        for kind in ["artist", "album", "playlist", "track"] {
            let expected = format!("spotify:{kind}:{id}");
            assert_eq!(uri(&format!("https://open.spotify.com/{kind}/{id}?si=ignored")).unwrap(), expected);
            assert_eq!(uri(&expected).unwrap(), expected);
        }
        assert!(uri(&format!("https://open.spotify.com.example/track/{id}")).is_err());
        assert!(uri("spotify:track:../../me").is_err());
        assert!(target("seek", "4294967295").is_err());
        assert!(target("queue", &format!("spotify:artist:{id}")).is_err());
    }
    #[test]
    fn simulated_device() {
        use std::{
            io::{Read, Write},
            net::TcpListener,
        };
        for status in [204, 302, 401, 403, 404, 429, 503, 0] {
            let socket = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/next", socket.local_addr().unwrap());
            let server = std::thread::spawn(move || {
                let (mut client, _) = socket.accept().unwrap();
                client.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
                let mut data = Vec::new();
                while !data.ends_with(b"\r\n\r\n") && data.len() < 4096 {
                    let mut byte = [0];
                    client.read_exact(&mut byte).unwrap();
                    data.push(byte[0]);
                }
                let headers = String::from_utf8(data).unwrap().to_lowercase();
                assert!(headers.starts_with("post /next "));
                assert!(headers.contains("authorization: bearer sample"));
                if status != 0 {
                    write!(
                        client,
                        "HTTP/1.1 {status} Test\r\nLocation: /other\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    )
                    .unwrap();
                }
            });
            let reply = dispatch(&url, true, None, "sample");
            server.join().unwrap();
            match status {
                204 => assert!(reply.is_ok()),
                0 => assert_eq!(reply, Err(NETWORK)),
                302 => assert!(reply.is_err()),
                code => assert_eq!(reply, Err(problem(code))),
            }
        }
    }

    #[test]
    fn fixed_commands() {
        assert_eq!(command("next"), Ok(("next", true)));
        assert_eq!(command("repeat-all"), Ok(("repeat?state=context", false)));
        assert!(command("../me").is_err());
        assert_eq!(problem(401), LOGIN);
        for code in [403, 404, 429, 503] {
            assert_ne!(problem(code), problem(400));
        }
    }
}
