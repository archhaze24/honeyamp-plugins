//! Edit a single occurrence against the revision shown in the player.
use super::{Reply, SIGN_IN, SIZE, array, label, locale, playback};
use honeyamp_yandex_music::{Account, Error, Shelf, account_status, response};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;

const CHOICES: usize = 100;
const FAVORITES: u64 = 3;

#[derive(Deserialize, Serialize)]
enum Step {
    Picker { cursor: Option<(u64, u64)>, russian: bool },
    Lists { uid: u64, offset: usize, russian: bool },
    Account(Edit),
    Album(Edit),
    Detail(Edit),
    Submitted(Change),
    Verify(Change),
}

#[derive(Deserialize, Serialize)]
struct Edit {
    uid: u64,
    kind: u64,
    track: u64,
    album: Option<u64>,
    entry: Option<(u64, u64)>,
}

#[derive(Deserialize, Serialize)]
struct Change {
    edit: Edit,
    revision: u64,
    expected_count: u64,
}

fn decimal(s: &str) -> Option<u64> {
    let n = s.parse::<u64>().ok()?;
    (n.to_string() == s).then_some(n)
}

fn pair(s: &str) -> Option<(u64, u64)> {
    let (a, b) = s.split_once(':')?;
    Some((decimal(a)?, decimal(b)?))
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| decimal(v.as_str()?))
}

pub(super) fn editable_kind(playlist: &Value, uid: u64) -> Option<u64> {
    let owner = &playlist["owner"]["uid"];
    if uid == 0
        || number(&playlist["uid"]) != Some(uid)
        || (!owner.is_null() && number(owner) != Some(uid))
        || playlist["available"] == false
        || playlist["isGenerated"] == true
        || !playlist["generatedPlaylistType"].is_null()
        || !playlist["madeFor"].is_null()
        || playlist["madeForUser"].is_object()
        || !playlist["artistPlaylistType"].is_null()
    {
        return None;
    }
    number(&playlist["kind"]).filter(|&n| n != 0 && n != FAVORITES)
}

pub(super) fn can_identify_track(item: &Value) -> bool {
    item["kind"] == "track" && playback::track_id(&item["id"]).is_ok()
}

pub(super) fn offer_add(page: &mut Value) {
    fn offer(item: &mut Value) {
        if can_identify_track(item) {
            item["playlist_edit"] = json!({"add":true});
        }
    }
    for item in page["items"].as_array_mut().into_iter().flatten().filter(|item| item["play"] == true) {
        offer(item);
    }
    if let Some(subject) = page.get_mut("subject") {
        offer(subject);
    }
}

// This context stays in the account lookup continuation, never in the public cache.
pub(super) fn list_context(list: &Value, id: &str, page: u64) -> Option<Value> {
    let (uid, kind) = pair(id.strip_prefix("personal:")?)?;
    let title = label(&list["title"]);
    let start = page_start(list, page)?;
    if title.is_empty() || editable_kind(list, uid) != Some(kind) {
        return None;
    }
    let revision = number(&list["revision"])?;
    Some(json!({"uid":uid,"title":title,"id":id,"revision":revision,"start":start}))
}

pub(super) fn offer_remove(page: &mut Value, list: &Value, uid: u64) {
    if list["uid"] != uid {
        return;
    }
    let (Some(revision), Some(start)) = (number(&list["revision"]), number(&list["start"])) else { return };
    for (offset, item) in page["items"].as_array_mut().into_iter().flatten().enumerate() {
        if can_identify_track(item) {
            let Some(index) = start.checked_add(offset as u64) else { break };
            item["playlist_edit"]["remove"] = json!({
                "playlist":list["id"], "title":list["title"], "entry":format!("{revision}:{index}")
            });
        }
    }
}

fn call(mut req: Value, step: Step) -> Reply {
    req["state"] = json!({"op":"playlist_edit","step":step});
    req["on_error"] = json!(true);
    Ok(json!({"$call":req}))
}

fn get(path: String, step: Step) -> Reply {
    call(json!({"method":"account.request","params":{"path":path}}), step)
}

fn failure(error: &str) -> Reply {
    Ok(json!({"ok":false,"error":error}))
}

pub fn start(method: &str, params: &Value) -> Reply {
    let item = &params["selection"];
    if item["kind"] != "track" || playback::track_parts(&item["id"]).is_err() {
        return if method == "playlist_choices" { Err("Invalid track".into()) } else { failure("not_allowed") };
    }
    let step = match method {
        "playlist_choices" => {
            let cursor = match &params["cursor"] {
                Value::Null => None,
                Value::String(s) => Some(pair(s).filter(|&(u, i)| u > 0 && i > 0).ok_or("Invalid cursor")?),
                _ => return Err("Invalid cursor".into()),
            };
            let russian = params["locale"].as_str().and_then(|s| s.split(['-', '_']).next()) == Some("ru");
            Step::Picker { cursor, russian }
        }
        "playlist_edit" => {
            let Some(edit) = Edit::parse(params) else { return failure("not_allowed") };
            Step::Account(edit)
        }
        _ => return Err("Unknown playlist request".into()),
    };
    call(account_status(), step)
}

fn choices(data: &Value, uid: u64, offset: usize, russian: bool) -> Reply {
    let lists = data.as_array().ok_or("Missing playlists")?;
    let mut seen = HashSet::new();
    let mut rows = lists
        .iter()
        .filter_map(|list| {
            let kind = editable_kind(list, uid)?;
            let title = label(&list["title"]);
            if title.is_empty() || !seen.insert(kind) {
                return None;
            }
            let mut item = json!({"id":format!("personal:{uid}:{kind}"),"title":title});
            if let Some(n) = number(&list["trackCount"]) {
                item["subtitle"] = json!(locale::tracks(n, russian));
            }
            Some(item)
        })
        .skip(offset);
    let items = rows.by_ref().take(CHOICES).collect::<Vec<_>>();
    let next = rows.next().map(|_| format!("{uid}:{}", offset + CHOICES));
    Ok(json!({"items":items,"next_cursor":next}))
}

impl Edit {
    fn parse(params: &Value) -> Option<Self> {
        let (uid, kind) = pair(params["playlist"].as_str()?.strip_prefix("personal:")?)?;
        if uid == 0 || kind == 0 || kind == FAVORITES {
            return None;
        }
        let item = &params["selection"];
        let (track, release) = playback::track_parts(&item["id"]).ok()?;
        let album = match &item["album_id"] {
            Value::Null => release,
            Value::String(s) => {
                let id = s.strip_prefix("album:")?;
                if release.is_some_and(|r| r != id) || decimal(id)? == 0 {
                    return None;
                }
                Some(id)
            }
            _ => return None,
        };
        let entry = match params["op"].as_str()? {
            "add" if params["entry"].is_null() => None,
            "remove" => Some(pair(params["entry"].as_str()?).filter(|&(_, i)| u32::try_from(i).is_ok())?),
            _ => return None,
        };
        Some(Self { uid, kind, track: decimal(track)?, album: album.and_then(decimal), entry })
    }

    fn path(&self) -> String {
        format!("/users/{}/playlists/{}", self.uid, self.kind)
    }

    fn detail(self) -> Reply {
        let page = self.entry.map_or(0, |(_, i)| i / SIZE);
        get(format!("{}?page={page}&page-size={SIZE}", self.path()), Step::Detail(self))
    }

    // Positions include unavailable rows. Never search for the first matching ID.
    fn matches(&self, list: &Value, index: u64) -> bool {
        let row = &list["tracks"][(index % SIZE) as usize];
        let track = &row["track"];
        if page_start(list, index / SIZE).is_none()
            || (!row["id"].is_null() && number(&row["id"]) != Some(self.track))
            || (!track["id"].is_null() && number(&track["id"]) != Some(self.track))
            || (row["id"].is_null() && track["id"].is_null())
        {
            return false;
        }
        let Some(album) = self.album else { return true };
        if !row["albumId"].is_null() {
            return number(&row["albumId"]) == Some(album);
        }
        array(&track["albums"]).iter().any(|a| number(&a["id"]) == Some(album))
    }

    fn submit(self, list: &Value) -> Reply {
        if editable_kind(list, self.uid) != Some(self.kind) {
            return failure("not_allowed");
        }
        let Some(revision) = number(&list["revision"]) else { return failure("unavailable") };
        let Some(count) = count(list) else { return failure("unavailable") };
        let (diff, expected_count) = if let Some((shown, i)) = self.entry {
            if shown != revision || i >= count || !self.matches(list, i) {
                return failure("changed");
            }
            (json!([{"op":"delete","from":i,"to":i+1}]), count - 1)
        } else {
            let Some(album) = self.album else { return failure("unavailable") };
            let track = json!({"id":self.track.to_string(),"albumId":album.to_string()});
            (json!([{"op":"insert","at":count,"tracks":[track]}]), count + 1)
        };
        let form = json!({"kind":self.kind.to_string(),"revision":revision.to_string(),"diff":diff.to_string()});
        let path = format!("{}/change", self.path());
        call(
            json!({"method":"account.request","params":{"path":path,"method":"POST","form":form}}),
            Step::Submitted(Change { edit: self, revision, expected_count }),
        )
    }
}

fn count(list: &Value) -> Option<u64> {
    let pager = &list["pager"];
    let reported = &list["trackCount"];
    let total = number(if pager["total"].is_null() { reported } else { &pager["total"] })?;
    u32::try_from(total).ok()?;
    // On paged reads trackCount can describe just this page. A change reply
    // without a pager reports the size of the whole playlist instead.
    if !reported.is_null() && number(reported)? != total {
        let start = number(&pager["page"])?.checked_mul(SIZE)?;
        let rows = list["tracks"].as_array()?.len() as u64;
        if number(&pager["perPage"])? != SIZE
            || number(reported)? != rows
            || rows != total.checked_sub(start)?.min(SIZE)
        {
            return None;
        }
    }
    Some(total)
}

fn page_start(list: &Value, page: u64) -> Option<u64> {
    let total = count(list)?;
    let pager = &list["pager"];
    let start = page.checked_mul(SIZE)?;
    if (page > 0 || !pager["page"].is_null()) && number(&pager["page"]) != Some(page)
        || start.checked_add(array(&list["tracks"]).len() as u64)? > total
    {
        return None;
    }
    // A one-page response can cap perPage at the playlist length.
    if !pager["perPage"].is_null() {
        let size = number(&pager["perPage"])?;
        if size != SIZE && !(page == 0 && size == total && total < SIZE) {
            return None;
        }
    }
    Some(start)
}

impl Change {
    fn confirmed(&self, data: &Value, verify: bool) -> bool {
        editable_kind(data, self.edit.uid) == Some(self.edit.kind)
            && number(&data["revision"]).is_some_and(|n| n > self.revision && (!verify || n - self.revision == 1))
            && count(data) == Some(self.expected_count)
            && (!verify || self.edit.entry.is_some() || self.edit.matches(data, self.expected_count - 1))
    }

    fn finish(self, v: &Value, data: Option<Value>, verify: bool) -> Reply {
        if data.is_some_and(|data| self.confirmed(&data, verify)) {
            return Ok(json!({"ok":true}));
        }
        if verify {
            return failure("uncertain");
        }
        let result = &v["result"];
        let status = result["status"].as_u64();
        let accepted = matches!(status, Some(200..=299)) || v["error"]["code"] == "response_too_large";
        match status {
            Some(409 | 412) => failure("changed"),
            Some(401 | 403) => failure("not_allowed"),
            Some(400..=499) => failure("unavailable"),
            _ if !result["retry_after_seconds"].is_null() => failure("uncertain"),
            // After a lost reply a lower count alone cannot identify which occurrence was removed.
            _ if !accepted && self.edit.entry.is_some() => failure("uncertain"),
            _ => {
                // A lost or oversized reply can follow a successful write. Only read back once.
                let page = if self.edit.entry.is_some() { 0 } else { (self.expected_count - 1) / SIZE };
                get(format!("{}?page={page}&page-size={SIZE}", self.edit.path()), Step::Verify(self))
            }
        }
    }
}

pub fn resume(v: &Value) -> Reply {
    let step: Step = serde_json::from_value(v["state"]["step"].clone()).map_err(|_| "Invalid playlist request")?;
    let data = match v["error"]["code"].as_str() {
        Some("sign_in_required") => Err(Error::SignIn),
        Some(_) => Err(Error::Invalid),
        None => response(&v["result"]),
    };
    match (step, data) {
        (Step::Submitted(_), Err(Error::SignIn)) => failure("not_allowed"),
        (Step::Submitted(change), data) => change.finish(v, data.ok(), false),
        (Step::Verify(change), data) => change.finish(v, data.ok(), true),
        (Step::Picker { cursor, russian }, data) => {
            let account = Account::parse(&data.map_err(playback::message)?).map_err(playback::message)?;
            let uid = account.uid();
            let offset = match cursor {
                None => 0,
                Some((owner, i)) if owner == uid => usize::try_from(i).map_err(|_| "Invalid cursor")?,
                _ => return Err(SIGN_IN.into()),
            };
            call(account.request(Shelf::Owned), Step::Lists { uid, offset, russian })
        }
        (Step::Lists { uid, offset, russian }, data) => {
            choices(&data.map_err(playback::message)?, uid, offset, russian)
        }
        (_, Err(Error::SignIn | Error::Denied)) => failure("not_allowed"),
        (_, Err(_)) => failure("unavailable"),
        (Step::Account(edit), Ok(data)) => {
            if !Account::parse(&data).is_ok_and(|a| a.uid() == edit.uid) {
                return failure("not_allowed");
            }
            if edit.entry.is_none() && edit.album.is_none() {
                return get(format!("/tracks?track-ids={}", edit.track), Step::Album(edit));
            }
            edit.detail()
        }
        (Step::Album(mut edit), Ok(data)) => {
            let Some(track) = array(&data).iter().find(|t| number(&t["id"]) == Some(edit.track)) else {
                return failure("unavailable");
            };
            edit.album = number(&track["albums"][0]["id"]).filter(|&n| n > 0);
            if track["available"] == false || edit.album.is_none() {
                return failure("unavailable");
            }
            edit.detail()
        }
        (Step::Detail(edit), Ok(data)) => edit.submit(&data),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(call: &Value, data: Value) -> Value {
        assert_eq!(call["$call"]["method"], "account.request");
        assert!(call["$call"]["params"]["cache_read"].is_null());
        let body = json!({"result":data}).to_string();
        resume(&json!({"state":call["$call"]["state"],"result":{"status":200,"text":body}})).unwrap()
    }

    fn login(call: &Value) -> Value {
        assert_eq!(call["$call"]["params"], json!({"path":"/account/status"}));
        api(call, json!({"account":{"uid":"42"}}))
    }

    fn edit(op: &str, id: &str, entry: Value) -> Value {
        let params = json!({"op":op,"playlist":"personal:42:9","entry":entry,"selection":{"kind":"track","id":id}});
        start("playlist_edit", &params).unwrap()
    }

    fn diff(post: &Value) -> Value {
        let params = &post["$call"]["params"];
        assert_eq!(params["path"], "/users/42/playlists/9/change");
        assert_eq!(params["method"], "POST");
        assert_eq!(params["form"]["kind"], "9");
        assert_eq!(params["form"]["revision"], "7");
        serde_json::from_str(params["form"]["diff"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn picker_filters_before_paging_and_binds_the_cursor_to_the_account() {
        let mut params = json!({"selection":{"kind":"track","id":"track:8"},"locale":"ru-RU"});
        let first = login(&start("playlist_choices", &params).unwrap());
        assert_eq!(first["$call"]["params"]["path"], "/users/42/playlists/list");
        let mut lists = vec![
            json!({"uid":43,"kind":9,"title":"Other"}),
            json!({"uid":42,"kind":3,"title":"Likes"}),
            json!({"uid":42,"kind":7,"title":"Mix","generatedPlaylistType":"daily"}),
            json!({"uid":42,"kind":8,"title":"Other","owner":{"uid":43}}),
            json!({"uid":42,"kind":"10","title":"  First  ","trackCount":1}),
        ];
        lists.extend((10..=110).map(|k| json!({"uid":42,"kind":k,"title":"Night"})));
        let page = api(&first, json!(lists));
        assert_eq!(array(&page["items"]).len(), 100);
        assert_eq!(page["items"][0], json!({"id":"personal:42:10","title":"First","subtitle":"1 трек"}));
        params["cursor"] = page["next_cursor"].clone();
        let second = start("playlist_choices", &params).unwrap();
        let last = api(&login(&second), json!(lists));
        assert_eq!(last["items"], json!([{"id":"personal:42:110","title":"Night"}]));
        assert!(last["next_cursor"].is_null());
        let body = json!({"result":{"account":{"uid":43}}}).to_string();
        assert!(resume(&json!({"state":second["$call"]["state"],"result":{"status":200,"text":body}})).is_err());
    }

    #[test]
    fn append_uses_the_selected_edition_or_resolves_a_missing_album() {
        let list = json!({"uid":42,"kind":9,"revision":7,"trackCount":24});
        let detail = login(&edit("add", "track:8:album:6", Value::Null));
        let post = api(&detail, list.clone());
        assert_eq!(diff(&post), json!([{"op":"insert","at":24,"tracks":[{"id":"8","albumId":"6"}]}]));
        let lookup = login(&edit("add", "track:8", Value::Null));
        assert_eq!(lookup["$call"]["params"]["path"], "/tracks?track-ids=8");
        assert_eq!(api(&lookup, json!([{"id":7,"albums":[{"id":6}]}]))["error"], "unavailable");
        let detail = api(&lookup, json!([{"id":"8","albums":[{"id":6}]}]));
        assert_eq!(diff(&api(&detail, list)), diff(&post));
        let verify = resume(&json!({"state":post["$call"]["state"],"error":{"code":"response_too_large"}})).unwrap();
        assert_eq!(verify["$call"]["params"], json!({"path":"/users/42/playlists/9?page=1&page-size=24"}));
        let mut after = json!({"uid":42,"kind":9,"revision":8,"trackCount":25,"pager":{"page":1},
            "tracks":[{"id":8,"albumId":6}]});
        assert_eq!(api(&verify, after.clone()), json!({"ok":true}));
        after["tracks"][0]["id"] = json!(7);
        assert_eq!(api(&verify, after), json!({"ok":false,"error":"uncertain"}));
    }

    #[test]
    fn append_uses_the_total_across_pages_and_verifies_the_last_page() {
        let detail = login(&edit("add", "track:8:album:6", Value::Null));
        let mut first = json!({"uid":42,"kind":9,"revision":7,"trackCount":24,
            "pager":{"total":30,"perPage":24,"page":0},"tracks":vec![Value::Null;24]});
        let post = api(&detail, first.clone());
        assert_eq!(diff(&post)[0]["at"], 30);
        let verify = resume(&json!({"state":post["$call"]["state"],"error":{"code":"response_too_large"}})).unwrap();
        assert_eq!(verify["$call"]["params"]["path"], "/users/42/playlists/9?page=1&page-size=24");
        let mut last = json!({"uid":42,"kind":9,"revision":8,"trackCount":7,
            "pager":{"total":31,"perPage":24,"page":1},"tracks":vec![Value::Null;7]});
        last["tracks"][6] = json!({"id":"8","track":{"id":8,"albums":[{"id":6}]}});
        assert_eq!(api(&verify, last), json!({"ok":true}));
        first["trackCount"] = json!(23);
        assert_eq!(api(&detail, first.clone())["error"], "unavailable");
        first["tracks"].as_array_mut().unwrap().pop();
        assert_eq!(api(&detail, first)["error"], "unavailable");
    }

    #[test]
    fn removal_accepts_a_short_single_page_and_uses_global_offsets_on_later_pages() {
        for (total, size, page, rows, position) in [(3, 3, 0, 3, 1), (30, 24, 1, 6, 29)] {
            let mut list = json!({"uid":42,"kind":9,"revision":7,"title":"Mix","trackCount":rows,
                "pager":{"total":total,"perPage":size,"page":page},"tracks":vec![Value::Null;rows]});
            list["tracks"][position % 24] = json!({"id":8,"track":{"id":"8","albums":[{"id":6}]}});
            let ctx = list_context(&list, "personal:42:9", page).unwrap();
            assert_eq!(ctx["start"], page * SIZE);
            let detail = login(&edit("remove", "track:8:album:6", json!(format!("7:{position}"))));
            let post = api(&detail, list.clone());
            assert_eq!(diff(&post), json!([{"op":"delete","from":position,"to":position+1}]));
            list["pager"]["perPage"] = json!(2);
            assert!(list_context(&list, "personal:42:9", page).is_none());
            assert!(api(&detail, list).get("$call").is_none());
        }
    }

    #[test]
    fn delete_uses_the_raw_offset_even_after_a_gap_and_a_duplicate() {
        let detail = login(&edit("remove", "track:8:album:6", json!("7:26")));
        assert_eq!(detail["$call"]["params"]["path"], "/users/42/playlists/9?page=1&page-size=24");
        let row = json!({"id":"8","albumId":"6","track":{"id":8}});
        let mut list = json!({"uid":42,"kind":9,"revision":7,"pager":{"total":27,"page":1},"tracks":[row,null,row]});
        let post = api(&detail, list.clone());
        assert_eq!(diff(&post), json!([{"op":"delete","from":26,"to":27}]));
        assert_eq!(api(&post, json!({"uid":42,"kind":9,"revision":8,"trackCount":26})), json!({"ok":true}));
        let stale = resume(&json!({"state":post["$call"]["state"],"result":{"status":412}})).unwrap();
        assert_eq!(stale, json!({"ok":false,"error":"changed"}));
        let lost = resume(&json!({"state":post["$call"]["state"],"error":{"code":"host_error"}})).unwrap();
        assert_eq!(lost, json!({"ok":false,"error":"uncertain"}));
        list["revision"] = json!(8);
        assert_eq!(api(&detail, list.clone())["error"], "changed");
        list["revision"] = json!(7);
        list["tracks"][2]["albumId"] = json!(9);
        assert_eq!(api(&detail, list.clone())["error"], "changed");
        list["tracks"][2] = Value::Null;
        assert_eq!(api(&detail, list)["error"], "changed");
    }

    #[test]
    fn invalid_targets_and_changed_accounts_cannot_write() {
        let account = edit("add", "track:8:album:6", Value::Null);
        assert_eq!(api(&account, json!({"account":{"uid":43}}))["error"], "not_allowed");
        let detail = login(&account);
        let other = json!({"uid":42,"kind":10,"revision":7,"trackCount":0});
        assert_eq!(api(&detail, other)["error"], "not_allowed");
        for entry in [json!("7:-1"), json!("7:1:0"), json!("07:1"), Value::Null] {
            assert_eq!(edit("remove", "track:8", entry)["error"], "not_allowed");
        }
        for playlist in ["playlist:42:9", "personal:42:3", "personal:42:9?x", "personal:0:9"] {
            let p = json!({"op":"add","playlist":playlist,"selection":{"id":"track:8","kind":"track"}});
            assert_eq!(start("playlist_edit", &p).unwrap()["error"], "not_allowed");
        }
    }
}
