use super::*;
use honeyamp_plugins::source;

const HOST: &str = "music.example.org";

#[test]
fn server_requires_one_supported_network_permission() {
    let manifest = |host: &str| json!({"permissions":["native_code",{"network":host}]});
    assert_eq!(server(&manifest("audio.example.net")), Ok("audio.example.net"));
    assert!(server(&json!({"permissions":["native_code"]})).is_err());
    assert!(server(&json!({"permissions":[{"network":HOST},{"network":"audio.example.net"}]})).is_err());
    for host in ["music.local", "music.localhost", "music.internal", "home.arpa", "audio.home.arpa"] {
        assert!(server(&manifest(host)).is_err());
    }
    let longest = format!("{}.{}.{}.org", "a".repeat(60), "b".repeat(60), "c".repeat(59));
    assert_eq!(server(&manifest(&longest)), Ok(longest.as_str()));
    assert!(server(&manifest(&format!("x{longest}"))).is_err());
}

fn fake(_: &str) -> Result<String, &'static str> {
    Ok(format!("nds_{}", "x".repeat(22)))
}

fn call(request: &source::Request) -> Reply {
    let params = json!({"interface":request.interface(),"method":request.method(),"params":request.params().unwrap()});
    dispatch(Request { method: "interface.call".into(), params }, HOST, fake)
}

fn resume(call: Value, mut data: Value) -> Reply {
    data["status"] = json!("ok");
    let text = json!({"subsonic-response":data}).to_string();
    let params = json!({"state":call["$call"]["state"],"result":{"text":text}});
    dispatch(Request { method: "resume".into(), params }, HOST, fake)
}

fn song(id: u32) -> Value {
    json!({"id":id.to_string(),"title":"Tone","artist":"Generator","duration":38,"suffix":"flac"})
}

#[test]
fn search_encodes_utf8_and_keeps_credentials_out_of_results() {
    let request = source::Request::Search { query: "Щ &apiKey=#?".into(), cursor: Some("1".into()) };
    let lookup = call(&request).unwrap();
    let effect = &lookup["$call"];
    assert_eq!(effect["method"], "http.get");
    assert_eq!(effect["params"]["host"], HOST);
    let path = effect["params"]["path"].as_str().unwrap();
    assert!(path.contains("query=%D0%A9%20%26apiKey%3D%23%3F&"));
    assert!(path.contains("songCount=31&songOffset=30"));
    assert!(!effect["state"].to_string().contains("apiKey"));
    let rows = (0..31).map(song).collect::<Vec<_>>();
    let result = resume(lookup, json!({"searchResult3":{"song":rows}})).unwrap();
    request.reply(result.clone()).unwrap();
    assert_eq!(result["items"].as_array().unwrap().len(), 30);
    assert_eq!(result["next_cursor"], "2");
    assert!(!result.to_string().contains(&fake(HOST).unwrap()));
}

#[test]
fn browse_album_and_detail_page_locally() {
    let browse = source::Request::Browse { tab: "albums".into(), cursor: None };
    let lookup = call(&browse).unwrap();
    assert!(lookup["$call"]["params"]["path"].as_str().unwrap().contains("getAlbumList2.view"));
    let data = json!({"albumList2":{"album":[{"name":"Lab","id":"a"}]}});
    let result = resume(lookup, data).unwrap();
    browse.reply(result.clone()).unwrap();
    let row = &result["items"][0];
    assert_eq!(row["open"], true);
    assert_eq!(row["play"], false);
    let detail = source::Request::Detail { id: row["id"].as_str().unwrap().into(), cursor: Some("1".into()) };
    let songs = (0..31).map(song).collect::<Vec<_>>();
    let result = resume(call(&detail).unwrap(), json!({"album":{"id":"a","song":songs}})).unwrap();
    detail.reply(result.clone()).unwrap();
    assert_eq!(result["items"][0]["id"], format!("{HOST}:track:30"));
    assert_eq!(result["items"][0]["play"], true);
    assert!(result["next_cursor"].is_null());
}

#[test]
fn resolve_checks_identity_and_has_no_local_fallback() {
    let request = source::Request::Resolve { id: format!("{HOST}:track:7") };
    let lookup = call(&request).unwrap();
    assert!(resume(lookup.clone(), json!({"song":song(8)})).is_err());
    let result = resume(lookup, json!({"song":song(7)})).unwrap();
    let stream = &result["stream"];
    assert_eq!(stream["duration_ms"], 38000);
    assert_eq!(stream["extension"], if cfg!(feature = "mp3") { "mp3" } else { "flac" });
    assert_eq!(stream["sequential"], true);
    let url = stream["url"].as_str().unwrap();
    assert!(url.starts_with("https://music.example.org/rest/stream.view?"));
    assert!(url.contains(if cfg!(feature = "mp3") { "&format=mp3&maxBitRate=128&" } else { "&format=raw&" }));
    assert!(url.ends_with(&fake(HOST).unwrap()));
    assert!(result.get("track_key").is_none());
    let reply = request.reply(result).unwrap();
    assert!(!format!("{reply:?}").contains(&fake(HOST).unwrap()));
    let saved = reply.into_value();
    assert_eq!(saved["stream"]["sequential"], true);
    assert!(saved["stream"].get("url").is_none());
    assert!(!saved.to_string().contains(&fake(HOST).unwrap()));
}

#[test]
fn reflected_urls_never_become_track_or_playlist_labels() {
    let key = fake(HOST).unwrap();
    let mut row = song(3);
    row["title"] = json!(format!("https://{HOST}/rest/stream?apiKey={key}"));
    let browse = source::Request::Browse { tab: "tracks".into(), cursor: None };
    let page = resume(call(&browse).unwrap(), json!({"searchResult3":{"song":[row]}})).unwrap();
    assert_eq!(page["items"][0]["title"], "Untitled");
    assert!(!page.to_string().contains(&key));
    assert!(!valid_id(&key));
}

#[test]
fn reflected_credentials_are_filtered_before_display_truncation() {
    let key = fake(HOST).unwrap();
    let prefix = "ю".repeat(487);
    let mut row = song(3);
    row["title"] = json!(format!("{prefix}{key}"));
    row["artist"] = json!(format!("https://{HOST}/rest/getSong.view?id=3&apiKey=redacted"));
    row["album"] = json!(format!("{}\n{}", &key[..10], &key[10..]));
    let request = source::Request::Resolve { id: format!("{HOST}:track:3") };
    let result = resume(call(&request).unwrap(), json!({"song":row})).unwrap();
    let saved = request.reply(result).unwrap().into_value();
    assert_eq!(saved["stream"]["title"], "Untitled");
    assert_eq!(saved["stream"]["artist"], "Unknown artist");
    assert_eq!(saved["stream"]["album"], "Unknown album");
    assert_eq!(label(&json!("ю".repeat(513)), "Untitled"), "ю".repeat(512));
}

#[test]
fn invalid_inputs_and_server_errors_do_not_leak_details() {
    for id in ["other.org:track:7", "music.example.org:album:7", "music.example.org:track:7&x=8"] {
        assert!(call(&source::Request::Resolve { id: id.into() }).is_err());
    }
    for cursor in ["-1", "100001", "2.1"] {
        assert!(call(&source::Request::Browse { tab: "tracks".into(), cursor: Some(cursor.into()) }).is_err());
    }
    let data = json!({"status":"failed","error":{"code":44,"message":"private details"}});
    assert_eq!(finish(HOST, Lookup::Song("7".into()), &data, fake), Err("Navidrome rejected the player API key."));
    assert!(credential::valid(&fake(HOST).unwrap()));
    assert!(!credential::valid(&format!("{}&x", fake(HOST).unwrap())));
}

#[test]
fn empty_page_stops_and_bad_tracks_cannot_play() {
    let browse = source::Request::Browse { tab: "tracks".into(), cursor: None };
    let lookup = call(&browse).unwrap();
    let empty = resume(lookup.clone(), json!({"searchResult3":{}})).unwrap();
    assert_eq!(empty, json!({"items":[],"next_cursor":null}));
    let data = json!({"searchResult3":{"song":[{"id":"t","duration":0,"title":"\n\u{2028}"}]}});
    let result = resume(lookup.clone(), data).unwrap();
    browse.reply(result.clone()).unwrap();
    assert_eq!(result["items"][0]["play"], false);
    assert!(resume(lookup, json!({"searchResult3":{"song":42}})).is_err());
}
