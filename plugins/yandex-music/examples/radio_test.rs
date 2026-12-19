//! A separate test provider. No Yandex API, account or audio is involved.
use honeyamp_plugin_sdk::{Request, Value, export};
use serde_json::json;

const TONE: &str = "https://raw.githubusercontent.com/web-platform-tests/wpt/31a60df6cde39587ff566e418bc02809d5bdc62c/webaudio/resources/sin_440Hz_-6dBFS_1s.wav";

fn metadata(n: u32) -> Value {
    json!({"title":format!("Tone {n}"),"artist":"Web Platform Tests","album":"440 Hz","duration_ms":1000,"extension":"wav"})
}

fn number(id: &Value) -> Option<u32> {
    id.as_str()?.parse::<u32>().ok().filter(|n| (1..=9).contains(n))
}

fn handle(r: Request) -> Result<Value, String> {
    let v = &r.params;
    let p = &v["params"];
    if r.method != "interface.call" {
        return Err("Expected an interface call".into());
    }
    match (v["interface"].as_str(), v["method"].as_str()) {
        (Some("honeyamp.music-source"), Some("describe")) => Ok(
            json!({"name":"Radio test tones","icon":"radio","search":false,"tabs":[{"id":"test","title":"Test tones"}]}),
        ),
        (Some("honeyamp.music-source"), Some("browse")) => Ok(json!({"items":[
            {"id":"1","kind":"track","title":"Play nine one-second test tones","subtitle":"440 Hz · Lower the volume first","play":true,"radio_cursor":"2"},
            {"id":"missing","kind":"track","title":"Unavailable test track","play":true}
        ]})),
        (Some("honeyamp.playback"), Some("resolve")) => {
            let mut stream = metadata(number(&p["id"]).ok_or("Test track unavailable")?);
            stream["url"] = json!(TONE);
            Ok(json!({"stream":stream}))
        }
        (Some("honeyamp.playback"), Some("metadata")) => Ok(Value::Array(
            p["ids"]
                .as_array()
                .ok_or("Missing IDs")?
                .iter()
                .map(|id| number(id).map_or(Value::Null, |n| json!({"stream":metadata(n)})))
                .collect(),
        )),
        (Some("honeyamp.radio"), Some("next")) => {
            let start = number(&p["cursor"]).filter(|n| matches!(n, 2 | 6)).ok_or("Invalid radio cursor")?;
            let items: Vec<_> = (start..start + 4).map(|n| json!({"id":n.to_string(),"stream":metadata(n)})).collect();
            Ok(json!({"items":items,"next_cursor":(start==2).then_some("6")}))
        }
        _ => Err("Unknown test operation".into()),
    }
}

export!(handle);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_radio_has_no_urls_in_pages() {
        for (cursor, next) in [("2", json!("6")), ("6", Value::Null)] {
            let reply = handle(Request {
                method: "interface.call".into(),
                params: json!({"interface":"honeyamp.radio","method":"next","params":{"cursor":cursor}}),
            })
            .unwrap();
            assert_eq!(reply["next_cursor"], next);
            assert_eq!(reply["items"].as_array().unwrap().len(), 4);
            assert!(!reply.to_string().contains("https:"));
        }
    }
}
