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

const COLLECTION: [(&str, &str); 5] = [
    ("library-artists", "Artists"),
    ("library-albums", "Albums"),
    ("library-owned", "My playlists"),
    ("library-playlists", "Liked playlists"),
    ("library-tracks", "Tracks"),
];

// New players browse the tracks tab separately so they can reuse the liked index.
fn shelf_count(shelves: bool) -> usize {
    COLLECTION.len() - usize::from(shelves)
}

pub fn collection(cursor: u32, shelves: bool) -> Reply {
    let count = shelf_count(shelves);
    let (tab, _) = COLLECTION[cursor as usize % count];
    let mut request = browse(tab, cursor / count as u32)?;
    request["$call"]["state"]["collection"] = json!(cursor);
    request["$call"]["state"]["shelves"] = json!(shelves);
    Ok(request)
}

// The remainder selects the shelf. The remaining digits
// identify a page within that shelf. Empty shelves have no visible page.
pub fn collection_page(mut reply: Value, cursor: u64, shelves: bool) -> Reply {
    if reply["$call"].is_object() {
        reply["$call"]["state"]["collection"] = json!(cursor);
        reply["$call"]["state"]["shelves"] = json!(shelves);
        return Ok(reply);
    }
    let count = shelf_count(shelves) as u64;
    let index = cursor % count;
    let next = if reply["next_cursor"].is_string() {
        Some(cursor + count)
    } else if index + 1 < count {
        Some(index + 1)
    } else {
        None
    };
    if array(&reply["items"]).is_empty() {
        return match next {
            Some(n) => collection(n as u32, shelves),
            None => Ok(reply),
        };
    }
    let layout = if reply["layout"] == "grid" { "grid" } else { "rows" };
    reply["sections"] = json!([{"start":0,"layout":layout,"title":COLLECTION[index as usize].1}]);
    reply["next_cursor"] = json!(next.map(|n| n.to_string()));
    Ok(reply)
}

pub fn like_actions(liked: bool) -> Value {
    if liked { json!(["unlike"]) } else { json!(["like"]) }
}

fn target(id: &Value) -> Option<(&str, &str)> {
    let (kind, n) = id.as_str()?.split_once(':')?;
    if kind == "track" {
        return Some((kind, playback::track_id(id).ok()?));
    }
    if kind == "playlist" || kind == "personal" {
        let (owner, list) = n.split_once(':')?;
        return [owner, list].iter().all(|v| digits(v) && !v.starts_with('0')).then_some(("playlist", n));
    }
    (matches!(kind, "artist" | "album") && digits(n) && !n.starts_with('0')).then_some((kind, n))
}

pub fn actions(item: &Value) -> Value {
    let personal = item["id"].as_str().is_some_and(|id| id.starts_with("personal:"));
    if personal && !item["liked"].is_boolean() {
        return json!([]);
    }
    if target(&item["id"])
        .is_some_and(|(kind, _)| if kind == "track" { item["play"] == true } else { item["open"].is_boolean() })
    {
        like_actions(item["liked"] == true)
    } else {
        json!([])
    }
}

pub fn like(selection: &Value, add: bool) -> Reply {
    let (kind, n) = target(&selection["id"]).ok_or("Invalid selection")?;
    let personal = selection["id"].as_str().is_some_and(|id| id.starts_with("personal:"));
    if personal && !selection["liked"].is_boolean() {
        return Err("Expected a liked playlist".into());
    }
    call(
        account_status(),
        json!({"op":"library:like","kind":kind,"id":n,"add":add,"update":selection["actions"].is_array()}),
    )
}

pub fn resume(op: &str, state: &Value, result: &Value) -> Reply {
    if op == "library:page" && state["tab"] == "library-tracks" && result["status"] == 200 {
        let reply = page(state, result)?;
        return if state["home"].is_object() { home(state, reply) } else { Ok(reply) };
    }
    let data = response(result).map_err(message)?;
    match op {
        "library:like" => {
            let account = Account::parse(&data).map_err(message)?;
            let action = if state["add"] == true { "add-multiple" } else { "remove" };
            let kind = state["kind"].as_str().ok_or("Missing kind")?;
            let path = format!("/users/{}/likes/{kind}s/{action}", account.uid());
            call(
                json!({"method":"account.request","params":{"method":"POST","path":path,"form":{format!("{kind}-ids"):state["id"]}}}),
                json!({"op":"library:changed","kind":kind,"add":state["add"],"update":state["update"]}),
            )
        }
        "library:changed" => {
            if data != "ok" && (state["kind"] != "track" || !data["revision"].is_number()) {
                return Err("Yandex Music did not confirm the change.".into());
            }
            let liked = state["add"] == true;
            let mut reply = json!({"message":if liked {"Added to your collection."}else{"Like removed."}});
            if state["update"] == true {
                reply["item_state"] = json!({"liked":liked,"actions":like_actions(liked)});
            }
            Ok(reply)
        }
        "library:account" => {
            let account = Account::parse(&data).map_err(message)?;
            let tab = state["tab"].as_str().ok_or("Missing tab")?;
            let shelf = shelf(tab)?;
            // Rich likes for an entire collection can exceed the broker response limit.
            let request = if shelf == Shelf::Albums {
                let index = state["page"].as_u64().ok_or("Missing page")?;
                let size = page_size(state);
                let path = format!("/users/{}/likes/albums?rich=true&page={index}&page-size={size}", account.uid());
                json!({"method":"account.request","params":{"path":path}})
            } else {
                account.request(shelf)
            };
            call(request, json!({"op":"library:page","uid":account.uid(),"tab":tab,"page":state["page"]}))
        }
        "library:page" => {
            let reply = page(state, &data)?;
            if state["tab"] == "home" || state["home"].is_object() { home(state, reply) } else { Ok(reply) }
        }
        "library:tracks" => {
            let by_id: std::collections::BTreeMap<_, _> =
                array(&data).iter().filter_map(|t| Some((format!("track:{}", number(&t["id"])?), t))).collect();
            let items = array(&state["ids"])
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    id.as_str()
                        .and_then(|id| by_id.get(id).copied())
                        .and_then(|t| {
                            let mut item = row("track", t)?;
                            if state["queue_metadata"] == true
                                && state["collection"].is_null()
                                && let Some(mut meta) = playback::stream(t)
                            {
                                if state["release_metadata"] == true {
                                    playback::release_details(&mut meta, &t["albums"][0]);
                                }
                                item["queue_metadata"] = meta;
                            }
                            Some(item)
                        })
                        .map(|mut item| {
                            item["liked"] = json!(true);
                            item
                        })
                        .unwrap_or_else(|| missing(i))
                })
                .collect();
            let mut reply = finish(items, state["more"] == true, state["page"].as_u64().unwrap_or_default())?;
            if state["index"].is_array() {
                reply["queue_ids"] = state["index"].clone();
            }
            if state["home"].is_object() { home(state, reply) } else { Ok(reply) }
        }
        _ => Err("Unknown library request".into()),
    }
}

fn missing(i: usize) -> Value {
    json!({"id":format!("missing:{i}"),"kind":"track","title":"Unavailable"})
}

const FIRST_TRACKS: usize = 24;
const MORE_TRACKS: usize = 60;

fn detailed_tracks(state: &Value) -> bool {
    state["queue_metadata"] == true
        && state["tab"] == "library-tracks"
        && state["home"].is_null()
        && state["collection"].is_null()
}

fn page_size(state: &Value) -> usize {
    if state["collection"].is_number() {
        60
    } else if detailed_tracks(state) {
        // Only the first page also carries the full queue index.
        if state["page"] == 0 { FIRST_TRACKS } else { MORE_TRACKS }
    } else {
        20
    }
}

fn page(state: &Value, data: &Value) -> Reply {
    let account = Account::parse(&json!({"account":{"uid":state["uid"]}})).map_err(message)?;
    let tab = state["tab"].as_str().ok_or("Missing tab")?;
    let shelf = shelf(tab)?;
    let index = state["page"].as_u64().ok_or("Missing page")?;
    let size = page_size(state);
    let offset = if shelf == Shelf::Albums {
        0
    } else if detailed_tracks(state) && index > 0 {
        usize::try_from(index - 1)
            .ok()
            .and_then(|n| n.checked_mul(MORE_TRACKS))
            .and_then(|n| n.checked_add(FIRST_TRACKS))
            .ok_or("Invalid cursor")?
    } else {
        usize::try_from(index).ok().and_then(|n| n.checked_mul(size)).ok_or("Invalid cursor")?
    };
    if shelf == Shelf::Tracks {
        let include_index = index == 0
            && state["queue_ids"] == true
            && state["liked_collection"] == true
            && state["home"].is_null()
            && state["collection"].is_null();
        let (page, queue) = account
            .liked_tracks(data["text"].as_str().ok_or("Missing tracks")?, offset, size, include_index)
            .map_err(message)?;
        let more = page.next.is_some();
        let ids = page.items.iter().flatten().filter_map(|s| s.strip_prefix("track:")).collect::<Vec<_>>();
        let mut reply = if ids.is_empty() {
            finish((0..page.items.len()).map(missing).collect(), more, index)?
        } else {
            playback::account(
                format!("/tracks?track-ids={}", ids.join(",")),
                json!({"op":"library:tracks","ids":page.items,"page":index,"more":more}),
            )?
        };
        if !queue.is_null() {
            if ids.is_empty() {
                reply["queue_ids"] = queue;
            } else {
                reply["$call"]["state"]["index"] = queue;
            }
        }
        return Ok(reply);
    }
    let page = account.page_with_size(shelf, data, offset, size).map_err(message)?;
    let more = page.next.is_some() || (shelf == Shelf::Albums && page.items.len() == size);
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
    let mut page = grid(items, more, index)?;
    if tab == "library-albums" && state["explicit"] == true && state["collection"].is_null() {
        page["prefetch_albums"] = json!(true);
    }
    if shelf == Shelf::Owned && state["links"] == true && state["collection"].is_null() {
        page["links"] = json!([{"id":"tab:library-playlists","title":"Liked playlists"}]);
    }
    Ok(page)
}

// Use one account lookup for the whole page. The host can insert local history after Radio.
fn home(state: &Value, mut reply: Value) -> Reply {
    let modern = state["explicit"] == true;
    let tab = state["tab"].as_str().ok_or("Missing tab")?;
    let (title, next) = match tab {
        "home" => ("Liked albums", if modern { "library-artists" } else { "library-owned" }),
        "library-artists" => ("Liked artists", "library-owned"),
        "library-owned" => ("My playlists", if modern { "library-tracks" } else { "" }),
        "library-tracks" => ("Recently liked tracks", ""),
        _ => return Err("Unknown home section".into()),
    };
    if reply["$call"].is_object() {
        let pending = &mut reply["$call"]["state"];
        for key in ["tab", "uid", "home"] {
            pending[key] = state[key].clone();
        }
        return Ok(reply);
    }
    let mut page = if tab == "home" {
        json!({"items":[{"id":"wave","title":"My Wave","kind":"station","play":true,
            "artwork":"https://avatars.yandex.net/get-music-misc/70850/img.5ec4fb88d7b1560bc894e184/400x400",
            "open":false,"radio_cursor":"start:wave"}],
            "sections":[{"title":"Radio","layout":"rows","start":0}]})
    } else {
        state["home"].clone()
    };
    let rows = array(&reply["items"]);
    if !rows.is_empty() {
        let layout = if tab == "library-tracks" { "rows" } else { "grid" };
        let mut section = json!({"title":title,"layout":layout,"start":array(&page["items"]).len()});
        if tab != "library-owned" && state["liked_sections"] == true {
            section["liked_collection"] = json!(true);
        }
        page["sections"].as_array_mut().ok_or("Missing sections")?.push(section);
        page["items"].as_array_mut().ok_or("Missing items")?.extend_from_slice(rows);
        if modern && state["links"] == true {
            let target = if tab == "home" { "library-albums" } else { tab };
            let links = page.as_object_mut().unwrap().entry("links").or_insert_with(|| json!([]));
            links.as_array_mut().unwrap().push(json!({"title":title,"id":format!("tab:{target}")}));
        }
    }
    if next.is_empty() {
        if modern {
            page["recent_title"] = json!("Recently played");
            page["prefetch_albums"] = json!(true);
        }
        return Ok(page);
    }
    let account = Account::parse(&json!({"account":{"uid":state["uid"]}})).map_err(message)?;
    call(
        account.request(shelf(next)?),
        json!({"op":"library:page","uid":account.uid(),"tab":next,"page":0,"home":page}),
    )
}
