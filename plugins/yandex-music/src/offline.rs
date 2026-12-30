//! Offline access follows the signed-in account's current library permissions.
use super::{Reply, Value, json};
use honeyamp_yandex_music::{Account, account_status, response};

pub(super) fn request(params: &Value) -> Reply {
    if params["method"] != "access" || !params["params"].as_object().is_some_and(|p| p.is_empty()) {
        return Err("Invalid offline access request.".into());
    }
    // Go straight to the account service. Cached status from browsing can predate a revocation.
    let mut call = account_status();
    call["state"] = json!({"op":"offline:access"});
    Ok(json!({"$call":call}))
}

pub(super) fn resume(params: &Value) -> Reply {
    let reply = &params["result"];
    match reply["status"].as_u64() {
        Some(200) => (),
        Some(401 | 403 | 404 | 410) => return Ok(access("signed-out", 0)),
        _ => return Err("Could not check offline access. Try again later.".into()),
    }
    let Ok(data) = response(reply) else {
        return Ok(access("unverified", 0));
    };
    let Ok(account) = Account::parse(&data) else {
        return Ok(access("signed-out", 0));
    };
    let expires = if account.service_available == Some(true) { deadline(&data) } else { None };
    Ok(access(&account.uid().to_string(), expires.unwrap_or(0)))
}

fn deadline(status: &Value) -> Option<u64> {
    let permissions = &status["permissions"];
    let grants = permissions["values"].as_array()?;
    if !grants.iter().any(|v| v == "library-cache") || !grants.iter().any(|v| v == "library-play") {
        return None;
    }
    let expires = chrono::DateTime::parse_from_rfc3339(permissions["until"].as_str()?).ok()?.timestamp();
    let now = chrono::DateTime::parse_from_rfc3339(status["account"]["now"].as_str()?).ok()?.timestamp();
    if expires <= now {
        return None;
    }
    u64::try_from(expires).ok()
}

fn access(account: &str, expires: u64) -> Value {
    let allowed = expires != 0;
    json!({"account":account, "expires":expires, "cache":allowed, "pin":allowed, "retain_on_logout":false})
}
