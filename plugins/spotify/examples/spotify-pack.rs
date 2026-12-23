use honeyamp_plugins::{MAX_MODULE, Manifest, Package};
use serde_json::{Value, json};
use std::{env, fs, io::Write};

fn manifest(client: &str) -> Result<Manifest, String> {
    let mut m: Value = serde_json::from_str(include_str!("../plugin.json")).map_err(|e| e.to_string())?;
    if client == "sample" {
        m["id"] = "honeyamp.spotify.sample".into();
        m["name"] = "Spotify sample".into();
        m.as_object_mut().unwrap().remove("account");
        m["permissions"] = json!(["native_code"]);
        m["actions"].as_object_mut().unwrap().retain(|k, v| !k.starts_with("soloist-") && v["targets"].is_array());
        m["settings"].as_object_mut().unwrap().retain(|k, _| !k.starts_with("soloist-"));
        m["settings"]["sample"] = json!({"kind":{"type":"bool"},"default":true,"label":"Sample responses","description":"Turn off to check the missing account error. This package has no network access through honeyamp."});
    } else if client == "personal" {
        // Each listener supplies their own public client ID in Settings.
    } else if client.len() == 32 && client.bytes().all(|b| b.is_ascii_hexdigit()) {
        m["account"]["client_id"] = client.into();
    } else {
        return Err("Use personal, sample or your public Spotify client ID.".into());
    }
    Manifest::parse(&serde_json::to_vec(&m).unwrap())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [client, bin, rest @ .., out] = args.as_slice() else {
        return Err("Use spotify-pack personal|sample|CLIENT_ID BINARY... OUTPUT.hamp".into());
    };
    if fs::metadata(bin)?.len() > MAX_MODULE as u64 {
        return Err("Plugin is too large.".into());
    }
    let package = if rest.is_empty() {
        Package::build(&manifest(client)?, &fs::read(bin)?)?
    } else {
        let builds = std::iter::once(bin).chain(rest).map(fs::read).collect::<Result<Vec<_>, _>>()?;
        Package::build_native_bundle(&manifest(client)?, &builds.iter().map(Vec::as_slice).collect::<Vec<_>>())?
    };
    fs::File::create_new(out)?.write_all(package.bytes())?;
    Ok(())
}

#[test]
fn profiles() {
    let offline = manifest("sample").unwrap();
    assert!(offline.account.is_none());
    assert_eq!(offline.permissions.len(), 1);
    assert!(!offline.actions.contains_key("soloist-session"));
    let live = manifest(&"0".repeat(32)).unwrap();
    assert!(live.account.is_some());
    assert!(live.actions["soloist-session"].start_when.is_none());
    assert_ne!(live.id, offline.id);
    assert!(manifest("CLIENT_ID").is_err());
}
