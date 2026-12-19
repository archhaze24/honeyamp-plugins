use super::*;
use honeyamp_yandex_music::{Account, Shelf, account_status, response};
use playback::message;

fn shelf(tab: &str) -> Result<Shelf, String> {
    match tab {
        "library-albums" | "home" => Ok(Shelf::Albums),
        "library-tracks" => Ok(Shelf::Tracks),
        "library-artists" => Ok(Shelf::Artists),
        "library-playlists" => Ok(Shelf::Playlists),
        "library-owned" => Ok(Shelf::Owned),
        _ => Err("Unknown collection".into()),
    }
}

fn call(mut req: Value, state: Value) -> Reply {
    req["state"] = state;
    Ok(json!({"$call":req}))
}

pub fn browse(tab: &str, page: u32) -> Reply {
    shelf(tab)?;
    if tab == "home" && page != 0 {
        return Err("Invalid cursor".into());
    }
    call(account_status(), json!({"op":"library:account","tab":tab,"page":page}))
}

fn track_actions(liked: Option<bool>) -> Value {
    match liked {
        Some(true) => json!(["unlike", "bookmark"]),
        Some(false) => json!(["like", "bookmark"]),
        None => json!(["like", "unlike", "bookmark"]),
    }
}

pub fn actions(item: &Value) -> Value {
    if item["play"] == true && playback::track_id(&item["id"]).is_ok() {
        track_actions(item["liked"].as_bool())
    } else if item["id"].as_str().is_some_and(public_id) {
        json!(["bookmark"])
    } else {
        json!([])
    }
}

pub fn like(selection: &Value, add: bool) -> Reply {
    let n = playback::track_id(&selection["id"])?;
    call(account_status(), json!({"op":"library:like","id":n,"add":add,"update":selection["actions"].is_array()}))
}

pub fn resume(op: &str, state: &Value, result: &Value) -> Reply {
    let data = response(result).map_err(message)?;
    match op {
        "library:like" => {
            let account = Account::parse(&data).map_err(message)?;
            let action = if state["add"] == true { "add-multiple" } else { "remove" };
            let path = format!("/users/{}/likes/tracks/{action}", account.uid());
            call(
                json!({"method":"account.request","params":{"method":"POST","path":path,"form":{"track-ids":state["id"]}}}),
                json!({"op":"library:changed","add":state["add"],"update":state["update"]}),
            )
        }
        "library:changed" => {
            if !data["revision"].is_number() && data != "ok" {
                return Err("Yandex Music did not confirm the change.".into());
            }
            let liked = state["add"] == true;
            let mut reply = json!({"message":if liked {"Track liked."}else{"Like removed."}});
            if state["update"] == true {
                reply["item_state"] = json!({"liked":liked,"actions":track_actions(Some(liked))});
            }
            Ok(reply)
        }
        "library:account" => {
            let account = Account::parse(&data).map_err(message)?;
            let tab = state["tab"].as_str().ok_or("Missing tab")?;
            call(
                account.request(shelf(tab)?),
                json!({"op":"library:page","uid":account.uid(),"tab":tab,"page":state["page"]}),
            )
        }
        "library:home" => {
            let mut rows = vec![json!({"id":"wave","title":"My Wave","kind":"station","play":true,
                "open":false,"radio_cursor":"start:wave"})];
            let mut sections = vec![json!({"title":"Radio","layout":"rows","start":0})];
            let playlists = page(&json!({"tab":"library-owned","page":0,"uid":state["uid"]}), &data)?;
            for (title, items) in [("Liked albums", &state["albums"]), ("My playlists", &playlists["items"])] {
                if !array(items).is_empty() {
                    sections.push(json!({"title":title,"layout":"grid","start":rows.len()}));
                    rows.extend(array(items).iter().take(8).cloned());
                }
            }
            Ok(json!({"items":rows,"sections":sections}))
        }
        "library:page" => page(state, &data),
        "library:tracks" => {
            let items = array(&state["ids"])
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    playback::find(&data, id)
                        .and_then(|t| row("track", t))
                        .map(|mut item| {
                            item["liked"] = json!(true);
                            item
                        })
                        .unwrap_or_else(|| missing(i))
                })
                .collect();
            finish(items, state["more"] == true, state["page"].as_u64().unwrap_or_default())
        }
        _ => Err("Unknown library request".into()),
    }
}

fn missing(i: usize) -> Value {
    json!({"id":format!("missing:{i}"),"kind":"track","title":"Unavailable"})
}

fn page(state: &Value, data: &Value) -> Reply {
    let account = Account::parse(&json!({"account":{"uid":state["uid"]}})).map_err(message)?;
    let tab = state["tab"].as_str().ok_or("Missing tab")?;
    let shelf = shelf(tab)?;
    let index = state["page"].as_u64().ok_or("Missing page")?;
    let offset = usize::try_from(index).ok().and_then(|n| n.checked_mul(20)).ok_or("Invalid cursor")?;
    let page = account.page(shelf, data, offset).map_err(message)?;
    let more = page.next.is_some();
    if shelf == Shelf::Tracks {
        let ids = page.items.iter().flatten().filter_map(|s| s.strip_prefix("track:")).collect::<Vec<_>>();
        if ids.is_empty() {
            return finish((0..page.items.len()).map(missing).collect(), more, index);
        }
        return playback::account(
            format!("/tracks?track-ids={}", ids.join(",")),
            json!({"op":"library:tracks","ids":page.items,"page":index,"more":more}),
        );
    }
    let kind = match shelf {
        Shelf::Albums => "album",
        Shelf::Artists => "artist",
        _ => "playlist",
    };
    let items = page
        .items
        .iter()
        .zip(array(data).iter().skip(offset))
        .filter_map(|(id, v)| {
            let id = id.as_ref()?;
            let detail = v.get(kind).unwrap_or(v);
            let mut item = row(kind, detail).or_else(|| row(kind, v))?;
            if item["id"] != *id {
                return None;
            }
            if kind == "playlist" {
                item["id"] = json!(id.replacen("playlist:", "personal:", 1));
            }
            if shelf != Shelf::Owned {
                item["liked"] = json!(true);
            }
            Some(item)
        })
        .collect::<Vec<_>>();
    if tab == "home" {
        return call(
            account.request(Shelf::Owned),
            json!({"op":"library:home","uid":account.uid(),
            "albums":items.into_iter().take(8).collect::<Vec<_>>()}),
        );
    }
    grid(items, more, index)
}
