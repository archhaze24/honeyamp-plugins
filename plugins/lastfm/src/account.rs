use crate::api::{self, Session};
use sha2::{Digest, Sha256};
use std::path::Path;

const STORE: &str = "com.archhaze.honeyamp.lastfm";
const ERROR: &str = "Cannot access Last.fm credentials. Check the system credential store and run login.";
enum Operation<'a> {
    Read,
    Write(&'a [u8]),
    Remove,
}

#[cfg(target_os = "macos")]
fn store(id: &str, op: Operation<'_>) -> Result<Vec<u8>, String> {
    use security_framework::passwords::*;
    match op {
        Operation::Read => get_generic_password(STORE, id),
        Operation::Write(data) => set_generic_password(STORE, id, data).map(|_| vec![]),
        Operation::Remove => delete_generic_password(STORE, id).map(|_| vec![]),
    }
    .map_err(|_| ERROR.into())
}

#[cfg(target_os = "linux")]
fn store(id: &str, op: Operation<'_>) -> Result<Vec<u8>, String> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    // Native actions start without a session environment. Use the user's standard bus.
    let uid = rustix::process::getuid().as_raw();
    let mut cmd = Command::new("/usr/bin/secret-tool");
    cmd.env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path=/run/user/{uid}/bus"));
    match op {
        Operation::Read => cmd.arg("lookup"),
        Operation::Write(_) => cmd.args(["store", "--label=Honeyamp Last.fm"]),
        Operation::Remove => cmd.arg("clear"),
    };
    let mut child = cmd
        .args(["service", STORE, "profile", id])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Install /usr/bin/secret-tool and unlock Secret Service.")?;
    let mut input = child.stdin.take().ok_or(ERROR)?;
    let sent = match op {
        Operation::Write(data) => input.write_all(data),
        _ => Ok(()),
    };
    drop(input);
    let output = child.wait_with_output().map_err(|_| ERROR)?;
    if sent.is_err() || !output.status.success() {
        return Err(ERROR.into());
    }
    Ok(output.stdout)
}

#[cfg(windows)]
fn store(id: &str, op: Operation<'_>) -> Result<Vec<u8>, String> {
    let entry = keyring::Entry::new(STORE, id).map_err(|_| ERROR)?;
    match op {
        Operation::Read => entry.get_secret(),
        Operation::Write(data) => entry.set_secret(data).map(|_| vec![]),
        Operation::Remove => entry.delete_credential().map(|_| vec![]),
    }
    .map_err(|_| ERROR.into())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn store(_: &str, _: Operation<'_>) -> Result<Vec<u8>, String> {
    Err("Last.fm sign-in requires macOS, Windows or Linux.".into())
}

pub fn fingerprint(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn id(dir: &Path) -> Result<String, String> {
    let path = dir.canonicalize().map_err(|_| "Cannot locate the plugin data folder.")?;
    Ok(fingerprint(path.as_os_str().as_encoded_bytes()))
}

pub fn load(dir: &Path) -> Result<Session, String> {
    let bytes = store(&id(dir)?, Operation::Read)?;
    serde_json::from_slice(&bytes).map_err(|_| ERROR.into())
}

pub fn logout(dir: &Path) -> Result<(), String> {
    store(&id(dir)?, Operation::Remove)?;
    Ok(())
}

pub fn login(dir: &Path) -> Result<(), String> {
    let key = rpassword::prompt_password("Last.fm API key: ").map_err(|_| "Use an interactive terminal.")?;
    let secret = rpassword::prompt_password("Shared secret: ").map_err(|_| "Cannot read the shared secret.")?;
    if key.len() != 32 || !key.bytes().all(|b| b.is_ascii_hexdigit()) || secret.trim().is_empty() {
        return Err("Check the API key and shared secret.".into());
    }
    let session = authorize(key, secret, api::auth, approve)?;
    let data = serde_json::to_vec(&session).map_err(|_| ERROR)?;
    store(&id(dir)?, Operation::Write(&data))?;
    eprintln!("Signed in. Start Last.fm in honeyamp to share plays.");
    Ok(())
}

fn approve(url: String) -> Result<(), String> {
    open::that(url).map_err(|_| "Cannot open the browser.")?;
    eprintln!("Approve access in your browser, then press Enter. Press Ctrl+C to cancel.");
    if std::io::stdin().read_line(&mut String::new()).unwrap_or_default() == 0 {
        return Err("Cancelled.".into());
    }
    Ok(())
}

fn authorize(
    key: String,
    secret: String,
    request: impl Fn(&str, &str, Option<&str>) -> Result<serde_json::Value, String>,
    browser: impl FnOnce(String) -> Result<(), String>,
) -> Result<Session, String> {
    let reply = request(&key, &secret, None)?;
    let token = reply["token"]
        .as_str()
        .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Last.fm returned an invalid token.")?;
    browser(format!("https://www.last.fm/api/auth/?api_key={key}&token={token}"))?;
    let result = request(&key, &secret, Some(token))?;
    let field = |k: &str| {
        result["session"][k].as_str().filter(|v| !v.is_empty()).map(str::to_owned).ok_or("Invalid Last.fm session.")
    };
    Ok(Session { key, secret, name: field("name")?, session: field("key")? })
}

#[test]
fn desktop_exchange_requires_browser_approval() {
    use serde_json::json;
    let token = "a".repeat(32);
    let session = authorize(
        "app".into(),
        "hidden".into(),
        |_, _, arg| {
            if let Some(value) = arg {
                assert_eq!(value, token);
                Ok(json!({"session":{"name":"listener","key":"synthetic"}}))
            } else {
                Ok(json!({"token":token}))
            }
        },
        |url| {
            assert_eq!(url, format!("https://www.last.fm/api/auth/?api_key=app&token={token}"));
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(session.name, "listener");
    let cancelled = authorize(
        "app".into(),
        "hidden".into(),
        |_, _, arg| {
            assert!(arg.is_none());
            Ok(json!({"token":token}))
        },
        |_| Err("cancelled".into()),
    );
    assert!(cancelled.is_err());
}
