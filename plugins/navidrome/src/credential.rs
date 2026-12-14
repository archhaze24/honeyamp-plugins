use std::process::Command;

const MISSING: &str = "Cannot read the Navidrome player API key. Check your system keyring.";

#[cfg(target_os = "linux")]
fn lookup(host: &str) -> Result<Command, &'static str> {
    use std::os::unix::fs::MetadataExt;

    // The host clears the environment before launching a native plugin.
    let uid = std::fs::metadata("/proc/self").map_err(|_| MISSING)?.uid();
    let mut command = Command::new("/usr/bin/secret-tool");
    command.env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path=/run/user/{uid}/bus"));
    command.args(["lookup", "service", "honeyamp.navidrome", "server", host]);
    Ok(command)
}

#[cfg(target_os = "macos")]
fn lookup(host: &str) -> Result<Command, &'static str> {
    let mut command = Command::new("/usr/bin/security");
    command.args(["find-generic-password", "-s", "honeyamp.navidrome", "-a", host, "-w"]);
    Ok(command)
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn lookup(_: &str) -> Result<Command, &'static str> {
    Err("Navidrome requires macOS Keychain or Linux Secret Service.")
}

pub fn key(host: &str) -> Result<String, &'static str> {
    if host == "music.example.org" {
        return Err("Rebuild the Navidrome plugin with your server name in plugin.json.");
    }
    let output = lookup(host)?.output().map_err(|_| MISSING)?;
    let value = std::str::from_utf8(&output.stdout).map_err(|_| MISSING)?.trim();
    if !output.status.success() || !valid(value) {
        return Err(MISSING);
    }
    Ok(value.to_owned())
}

pub fn valid(value: &str) -> bool {
    value.strip_prefix("nds_").is_some_and(|s| s.len() == 22 && s.bytes().all(|c| c.is_ascii_alphanumeric()))
}

// A misconfigured server can reflect a request URL into display metadata.
pub fn contains_key(text: &str) -> bool {
    text.match_indices("nds_").any(|(index, _)| text.get(index..index + 26).is_some_and(valid))
}
