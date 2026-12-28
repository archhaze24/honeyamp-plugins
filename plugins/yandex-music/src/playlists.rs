//! Public playlist pages can overlap. Keep this history out of track lists, where repeats matter.
use super::{Reply, array, cache, digits, get, grid, number, page_index, row};
use serde_json::{Value, json};

const SIZE: usize = 18;
// Two pages of decimal u64s fit within the player's 1024-byte cursor limit.
const HISTORY: usize = 2 * SIZE;

pub fn request(uid: &str, cursor: Option<&str>, tab: Option<&str>) -> Reply {
    if !digits(uid) {
        return Err("Use a numeric user ID for public playlists.".into());
    }
    let (page, recent) = match cursor {
        Some(s) if s.starts_with('[') && s.len() <= 1024 => {
            let (page, owner, recent): (u32, u64, Vec<u64>) = serde_json::from_str(s).map_err(|_| "Invalid cursor")?;
            if page == 0 || owner.to_string() != uid || recent.is_empty() || recent.len() > HISTORY {
                return Err("Invalid cursor".into());
            }
            (page, recent)
        }
        // Older players may still hold a page number from the previous plugin.
        _ => (page_index(cursor, u32::MAX)?, Vec::new()),
    };
    let mut call = get(format!("/users/{uid}/playlists/list?page={page}&page-size={SIZE}"), "public", page, uid)?;
    call["$call"]["state"]["recent"] = json!(recent);
    match tab {
        Some(key) => cache::first(call, key, page),
        None => Ok(call),
    }
}

pub fn page(state: &Value, data: &Value, uid: &str, index: u64) -> Reply {
    let rows = data.as_array().ok_or("Missing public playlists")?;
    let mut recent: Vec<u64> = array(&state["recent"]).iter().filter_map(Value::as_u64).collect();
    let mut items = Vec::new();
    for entry in rows {
        if entry["visibility"] != "public" || number(&entry["uid"]).as_deref() != Some(uid) {
            continue;
        }
        let Some(id) = number(&entry["kind"]).and_then(|kind| kind.parse::<u64>().ok()) else { continue };
        if let Some(i) = recent.iter().position(|&n| n == id) {
            recent.remove(i);
        } else if let Some(item) = row("playlist", entry) {
            items.push(item);
        } else {
            continue;
        }
        recent.push(id);
        if items.len() == SIZE {
            break;
        }
    }
    let mut page = grid(items, rows.len() == SIZE, index)?;
    if page["next_cursor"].is_string() {
        let owner = uid.parse::<u64>().map_err(|_| "Invalid playlist owner")?;
        let start = recent.len().saturating_sub(HISTORY);
        page["next_cursor"] = json!(json!([index + 1, owner, &recent[start..]]).to_string());
    }
    Ok(page)
}
