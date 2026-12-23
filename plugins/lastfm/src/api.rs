use crate::listen::{Listen, Track};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, time::Duration};

const ENDPOINT: &str = "https://ws.audioscrobbler.com/2.0/";
type Fields = BTreeMap<&'static str, String>;

#[derive(Serialize, Deserialize)]
pub struct Session {
    pub key: String,
    pub secret: String,
    pub name: String,
    pub session: String,
}

pub enum Submission {
    Now(Track),
    History(Listen),
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Accepted,
    Rejected,
    Retry(u64),
    Reconnect,
    Invalid,
}

fn signed(mut fields: Fields, key: &str, secret: &str) -> String {
    fields.insert("api_key", key.into());
    let mut hash = md5::Context::new();
    for (name, value) in &fields {
        hash.consume(name);
        hash.consume(value);
    }
    hash.consume(secret);
    fields.insert("api_sig", format!("{:x}", hash.finalize()));
    fields.insert("format", "json".into());
    form_urlencoded::Serializer::new(String::new()).extend_pairs(fields).finish()
}

fn client() -> ureq::Agent {
    ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent(concat!("honeyamp-lastfm/", env!("CARGO_PKG_VERSION")))
        .timeout_global(Some(Duration::from_secs(12)))
        .build()
        .into()
}

fn decode(response: &mut ureq::http::Response<ureq::Body>) -> Option<Value> {
    let bytes = response.body_mut().with_config().limit(131072).read_to_vec().ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub fn auth(key: &str, secret: &str, token: Option<&str>) -> Result<Value, String> {
    let mut fields = Fields::new();
    if let Some(t) = token {
        fields.insert("token", t.into());
        fields.insert("method", "auth.getSession".into());
    } else {
        fields.insert("method", "auth.getToken".into());
    }
    let query = signed(fields, key, secret);
    let mut reply = client().get(format!("{ENDPOINT}?{query}")).call().map_err(|_| "Cannot reach Last.fm.")?;
    let body = decode(&mut reply).ok_or("Invalid Last.fm response.")?;
    if let Some(code) = number(&body["error"]) {
        return Err(format!(
            "Last.fm error {code}. Check the app credentials and browser approval, then sign in again."
        ));
    }
    if !reply.status().is_success() {
        return Err("Last.fm sign-in failed.".into());
    }
    Ok(body)
}

impl Submission {
    fn form(&self, account: &Session) -> String {
        let mut fields = Fields::new();
        let track = match self {
            Self::Now(track) => {
                fields.insert("method", "track.updateNowPlaying".into());
                track
            }
            Self::History(listen) => {
                fields.insert("method", "track.scrobble".into());
                fields.insert("timestamp", listen.timestamp.to_string());
                &listen.track
            }
        };
        fields.insert("artist", track.artist.clone());
        fields.insert("track", track.title.clone());
        if let Some(album) = track.album.as_ref().filter(|a| !a.trim().is_empty()) {
            fields.insert("album", album.clone());
        }
        fields.insert("duration", (track.duration_ms / 1000).to_string());
        fields.insert("sk", account.session.clone());
        signed(fields, &account.key, &account.secret)
    }

    pub fn send(&self, account: &Session) -> Outcome {
        let Ok(mut response) = client()
            .post(ENDPOINT)
            .header("Content-Type", "application/x-www-form-urlencoded")
            .send(self.form(account))
        else {
            return Outcome::Retry(0);
        };
        let wait = response.headers().get("retry-after").and_then(|s| s.to_str().ok()?.parse().ok()).unwrap_or(0);
        let body = decode(&mut response).unwrap_or_default();
        classify(response.status().as_u16(), &body, matches!(self, Self::History(_)), wait)
    }
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

fn classify(status: u16, body: &Value, history: bool, wait: u64) -> Outcome {
    match number(&body["error"]) {
        Some(9) => return Outcome::Reconnect,
        Some(11 | 16 | 29) => return Outcome::Retry(wait),
        Some(6) => return Outcome::Rejected,
        Some(_) => return Outcome::Invalid,
        None => {}
    }
    if status != 200 {
        return Outcome::Retry(wait);
    }
    if !history {
        return if body["nowplaying"].is_object() { Outcome::Accepted } else { Outcome::Rejected };
    }
    let stats = &body["scrobbles"]["@attr"];
    match (number(&stats["accepted"]), number(&stats["ignored"])) {
        (Some(1), Some(0)) => Outcome::Accepted,
        (Some(0), Some(1)) => Outcome::Rejected,
        _ => Outcome::Retry(wait),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn only_history_includes_start_time() {
        let account =
            Session { key: "K".into(), secret: "S".into(), name: "example".into(), session: "session".into() };
        let track = Track { artist: "A & B".into(), title: "One".into(), album: None, duration_ms: 44000 };
        let now = Submission::Now(track.clone()).form(&account);
        assert!(now.contains("method=track.updateNowPlaying"));
        assert!(!now.contains("timestamp") && !now.contains("album"));
        let play = Submission::History(Listen { track, timestamp: 123 }).form(&account);
        assert!(play.contains("method=track.scrobble") && play.contains("timestamp=123"));
        assert!(play.contains("artist=A+%26+B") && play.contains("duration=44"));
    }
    #[test]
    fn signs_before_encoding_and_excludes_format() {
        let fields = Fields::from([("track", "А & B".into()), ("method", "test".into())]);
        let form = signed(fields, "K", "S");
        let digest = md5::compute("api_keyKmethodtesttrackА & BS");
        assert_eq!(form, format!("api_key=K&api_sig={digest:x}&format=json&method=test&track=%D0%90+%26+B"));
    }

    #[test]
    fn respects_api_errors_and_counts() {
        for code in [11, 16, 29] {
            assert_eq!(classify(200, &json!({"error":code}), true, 90), Outcome::Retry(90));
        }
        assert_eq!(classify(403, &json!({"error":"9"}), true, 0), Outcome::Reconnect);
        assert_eq!(classify(429, &Value::Null, true, 60), Outcome::Retry(60));
        assert_eq!(classify(200, &json!({}), true, 0), Outcome::Retry(0));
        assert_eq!(
            classify(200, &json!({"scrobbles":{"@attr":{"ignored":"1","accepted":"0"}}}), true, 0),
            Outcome::Rejected
        );
        assert_eq!(
            classify(200, &json!({"scrobbles":{"@attr":{"ignored":0,"accepted":1}}}), true, 0),
            Outcome::Accepted
        );
    }
}
