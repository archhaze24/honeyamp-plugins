use super::*;

// Hosts before source 1.1 omit locale and reject unknown fields on every row.
pub fn legacy(reply: &mut Value) {
    let Some(page) = reply.as_object_mut() else { return };
    page.remove("sections");
    if let Some(items) = page.get_mut("items").and_then(Value::as_array_mut) {
        items.retain(|i| i["kind"] != "station");
        for item in items.iter_mut().filter_map(Value::as_object_mut) {
            for key in ["liked", "disc", "number", "album_id", "artist_id"] {
                item.remove(key);
            }
        }
    }
}

// Translate the display copy after the last continuation. Cache entries remain
// language independent and catalog titles are never used as translation keys.
pub fn russian(reply: &mut Value) {
    if let Some(tabs) = reply.get_mut("tabs").and_then(Value::as_array_mut) {
        for tab in tabs {
            let name = match tab["id"].as_str().unwrap_or_default() {
                "home" => "Главная",
                "library-albums" => "Альбомы",
                "library-tracks" => "Любимые треки",
                "library-artists" => "Исполнители",
                "library-owned" => "Мои плейлисты",
                "library-playlists" => "Любимые плейлисты",
                "picks" => "Публичные плейлисты",
                "bookmarks" => "Закладки",
                _ => continue,
            };
            tab["title"] = json!(name);
        }
        reply["name"] = json!("Яндекс Музыка");
    }
    for field in ["categories", "links"] {
        for link in reply.get_mut(field).and_then(Value::as_array_mut).into_iter().flatten() {
            link["title"] = json!(match link["title"].as_str() {
                Some("Public playlists") => "Публичные плейлисты",
                Some("Liked playlists") => "Любимые плейлисты",
                Some("Tracks") => "Треки",
                Some("Artists") => "Исполнители",
                Some("Albums") => "Альбомы",
                Some("Playlists") => "Плейлисты",
                Some("All tracks") => "Все треки",
                Some("Also appears on") => "Также участвует",
                Some("Similar artists") => "Похожие исполнители",
                _ => continue,
            });
        }
    }
    if let Some(sections) = reply.get_mut("sections").and_then(Value::as_array_mut) {
        for section in sections {
            section["title"] = json!(match section["title"].as_str() {
                Some("Popular tracks") => "Популярные треки",
                Some("Albums") => "Альбомы",
                Some("Radio") => "Радио",
                Some("Liked albums") => "Любимые альбомы",
                Some("My playlists") => "Мои плейлисты",
                _ => continue,
            });
        }
    }
    if let Some(items) = reply.get_mut("items").and_then(Value::as_array_mut) {
        for item in items {
            translate_item(item);
        }
    }
}

fn translate_item(item: &mut Value) {
    let id = item["id"].as_str().unwrap_or_default();
    if id.starts_with("missing:") {
        item["title"] = json!("Недоступно");
        return;
    }
    if id == "wave" {
        item["title"] = json!("Моя волна");
        return;
    }
    if item["kind"] == "collection" {
        let title = item["title"].as_str().unwrap_or_default();
        let (key, suffix) = title.split_once(" · ").map_or((title, ""), |(k, _)| (k, &title[k.len()..]));
        let label = match key {
            "Tracks" => "Треки",
            "Albums" => "Альбомы",
            "Also appears on" => "Также участвует",
            "Similar artists" => "Похожие исполнители",
            "Similar tracks" => "Похожие треки",
            "Artist details" => "Об исполнителе",
            "Saved copy" => "Сохранённая копия",
            "Right-click a catalog item to save it here." => {
                "Чтобы добавить закладку, нажмите на запись правой кнопкой мыши."
            }
            _ => return,
        };
        let offline = key == "Saved copy";
        item["title"] = json!(format!("{label}{suffix}"));
        if matches!(item["subtitle"].as_str(), Some("Open grid" | "Open list")) {
            item["subtitle"] = Value::Null;
        } else if offline {
            item["subtitle"] = json!("Без сети доступен только сохранённый список.");
        }
        return;
    }
    if let Some(sub) = item["subtitle"].as_str() {
        let mut parts = sub.split(" · ").map(String::from).collect::<Vec<_>>();
        if let Some(first) =
            parts.first_mut().filter(|s| *s == "Unavailable" && item["play"] != true && item["kind"] == "track")
        {
            *first = "Недоступно".into();
        }
        if matches!(item["kind"].as_str(), Some("album" | "playlist"))
            && let Some(last) = parts.last_mut()
            && let Some((n, "track" | "tracks")) = last.split_once(' ')
            && let Ok(count) = n.parse::<u64>()
        {
            let noun = match (count % 100, count % 10) {
                (11..=14, _) => "треков",
                (_, 1) => "трек",
                (_, 2..=4) => "трека",
                _ => "треков",
            };
            *last = format!("{count} {noun}");
        }
        item["subtitle"] = json!(parts.join(" · ").chars().take(512).collect::<String>());
    }
}
