use crate::{catalog, connect};
use honeyamp_plugin_sdk::source::{Layout, Page};
use serde_json::{Value, json};
use std::collections::HashSet;

const FAILED: &str = "Spotify Home received an invalid page. Refresh Home.";

// Return each populated shelf immediately. A slow optional shelf must not hold up the first paint.
pub fn start(mut state: Value, limit: u32, cursor: &str) -> Result<Value, String> {
    state["limit"] = limit.into();
    state["home"] = true.into();
    let mut shelf = "recent";
    if !cursor.is_empty() {
        let (next, artist, name, seen): (String, String, String, Vec<String>) =
            serde_json::from_str(cursor).map_err(|_| FAILED)?;
        if (!artist.is_empty() && !catalog::valid_key(&artist))
            || seen.len() > 20
            || !seen.iter().all(|id| catalog::valid_key(id))
        {
            return Err(FAILED.into());
        }
        state["artist"] = artist.into();
        state["name"] = catalog::clean(&name).chars().take(48).collect::<String>().into();
        state["seen"] = seen.into();
        state["continuation"] = true.into();
        shelf = match next.as_str() {
            "playlists" => "playlists",
            "albums" => "albums",
            "more" => "more",
            "liked" => "liked",
            _ => return Err(FAILED.into()),
        };
    }
    request(state, shelf)
}

fn request(mut state: Value, shelf: &str) -> Result<Value, String> {
    let endpoint = match shelf {
        "recent" => "me/player/recently-played".into(),
        "playlists" => "me/playlists".into(),
        "albums" => "me/albums".into(),
        "liked" => "me/tracks".into(),
        "more" => {
            format!("artists/{}/albums", state["artist"].as_str().filter(|s| catalog::valid_key(s)).ok_or(FAILED)?)
        }
        _ => return Err(FAILED.into()),
    };
    let path = format!("/v1/{endpoint}?limit={}", state["limit"]);
    state["view"] = shelf.into();
    Ok(catalog::metadata(state, path))
}

fn account_error(error: &Value) -> &str {
    let message = error["message"].as_str().unwrap_or_default();
    let credentials = "honeyamp could not read your saved Spotify sign-in. Allow access if your system asks.";
    if message == "System credential storage unavailable." {
        return credentials;
    }
    if error["code"] == "network_disabled" || matches!(message, "Account access cancelled." | "Network access denied.")
    {
        return "Turn on network access under Network in honeyamp settings.";
    }
    // Older players reported credential store failures as host_error.
    if error["code"] == "credential_store_unavailable"
        || message.starts_with("Could not read the plugin session.")
        || message.starts_with("Could not save the plugin session.")
        || message == "Credential store timed out."
    {
        return if message.trim().is_empty() { credentials } else { message };
    }
    match message {
        "Set up the OAuth client in plugin settings first." => {
            "In honeyamp, open Settings → Plugins → Installed → Spotify and choose Sign in. Paste the Client ID from your Spotify Developer Dashboard app."
        }
        _ => "Spotify did not respond. Check your connection.",
    }
}

pub fn resume(mut state: Value, result: &Value, error: &Value) -> Result<Value, String> {
    if result["status"] == 429 {
        return Err(connect::problem(429).into());
    }
    if !error.is_null() {
        return Err(account_error(error).into());
    }
    let shelf = state["view"].as_str().ok_or(FAILED)?.to_owned();
    let data: Value = if result["status"] == 200 {
        serde_json::from_str(result["text"].as_str().unwrap_or_default()).unwrap_or_default()
    } else {
        Value::Null
    };
    let mut seen: Vec<String> = serde_json::from_value(state["seen"].take()).unwrap_or_default();
    let mut unique = HashSet::new();
    let mut rows = Vec::new();
    if let Some(items) = data["items"].as_array() {
        for entry in items.iter().take(10) {
            let item = match shelf.as_str() {
                "recent" => &entry["track"]["album"],
                "liked" => &entry["track"],
                "albums" => &entry["album"],
                _ => entry,
            };
            let Some(row) = catalog::row(item, &state).filter(|row| row["open"] == true) else { continue };
            let key = item["id"].as_str().ok_or(FAILED)?;
            if !unique.insert(key) {
                continue;
            }
            if item["type"] == "album" {
                if seen.iter().any(|id| id == key) {
                    continue;
                }
                if seen.len() < 20 {
                    seen.push(key.to_owned());
                }
                if state["artist"].as_str().unwrap_or_default().is_empty()
                    && let Some(id) = item["artists"][0]["id"].as_str().filter(|id| catalog::valid_key(id))
                    && let Some(name) =
                        item["artists"][0]["name"].as_str().map(catalog::clean).filter(|s| !s.is_empty())
                {
                    state["artist"] = id.into();
                    state["name"] = name.chars().take(48).collect::<String>().into();
                }
            }
            rows.push(row);
        }
    } else {
        if result["status"] == 403 {
            state["denied"] = true.into();
        } else {
            state["failed"] = true.into();
        }
    }
    let artist = state["artist"].as_str().unwrap_or_default();
    let name = state["name"].as_str().unwrap_or_default();
    let more = format!("More from {name}");
    let artist_link = format!("artist:{artist}");
    let (title, layout, link, next) = match shelf.as_str() {
        "recent" => ("Recently played", Layout::Grid, "", "playlists"),
        "playlists" => ("Your playlists", Layout::Grid, "tab:playlists", "albums"),
        "albums" => ("Saved albums", Layout::Grid, "tab:albums", if artist.is_empty() { "liked" } else { "more" }),
        "more" => (more.as_str(), Layout::Grid, artist_link.as_str(), "liked"),
        "liked" => ("Recently liked tracks", Layout::Rows, "tab:liked", ""),
        _ => return Err(FAILED.into()),
    };
    let mut page = Page::default();
    if rows.is_empty() {
        if next.is_empty() {
            if state["continuation"] == true {
                return Ok(page.finish(None));
            }
            if state["denied"] == true {
                return Err("Spotify denied access to Home. Run :spotify login to grant access.".into());
            }
            if state["failed"] == true {
                return Err(FAILED.into());
            }
            return Ok(page.finish(None));
        }
        state["seen"] = seen.into();
        return request(state, next);
    }
    if matches!(shelf.as_str(), "albums" | "liked") && state["liked_sections"] == true {
        page.liked_section(title, layout, rows);
    } else {
        page.section(title, layout, rows);
    }
    if state["links"] == true && !link.is_empty() {
        page.link(link, title);
    }
    let cursor = (!next.is_empty()).then(|| json!([next, artist, name, seen]).to_string());
    Ok(page.finish(cursor.as_deref()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home_error(error: Value) -> String {
        let start = start(json!({}), 10, "").unwrap();
        crate::resume(&json!({"state":start["$call"]["state"],"error":error})).unwrap_err()
    }

    #[test]
    fn home_preserves_the_credential_store_hint_from_the_player() {
        for (code, message) in [
            (
                "host_error",
                "Could not read the plugin session. Check that Secret Service is running and the keyring is unlocked.",
            ),
            ("host_error", "Could not save the plugin session. Check access to the system credential store."),
            ("host_error", "Credential store timed out."),
            ("credential_store_unavailable", "Unlock the system keyring."),
        ] {
            assert_eq!(home_error(json!({"code":code,"message":message})), message);
        }
        assert!(home_error(json!({"code":"credential_store_unavailable"})).contains("saved Spotify"));
    }

    #[test]
    fn home_distinguishes_sign_in_and_network_errors() {
        assert!(home_error(json!({"code":"sign_in_required"})).contains(":spotify login"));
        let denied = home_error(json!({"code":"network_disabled","message":"Network access denied."}));
        assert!(denied.contains("network access"));
        let network = home_error(json!({"code":"host_error","message":"Account request failed."}));
        assert!(network.contains("connection"));
    }
}
