//! Pengurai jawaban YouTube Music.
//!
//! Bentuk halamannya sering bergeser, jadi pengurai ini menelusuri seluruh
//! pohon dan mengenali rak dari nama renderer-nya, bukan dari letaknya.

use serde_json::Value;

use crate::model::{Card, CardKind, Item, Link, Page, Shelf, Source, Track};

const SHELVES: [&str; 5] = [
    "musicCarouselShelfRenderer",
    "musicShelfRenderer",
    "musicPlaylistShelfRenderer",
    "musicCardShelfRenderer",
    "gridRenderer",
];

const HEADERS: [&str; 5] = [
    "musicResponsiveHeaderRenderer",
    "musicImmersiveHeaderRenderer",
    "musicVisualHeaderRenderer",
    "musicDetailHeaderRenderer",
    "musicHeaderRenderer",
];

pub fn page(root: &Value, id: &str) -> Page {
    let mut page = Page::default();
    collect_shelves(root, &mut page.shelves);
    page.continuation = find(root, "nextContinuationData")
        .and_then(|c| c["continuation"].as_str())
        .or_else(|| {
            find(root, "continuationItemRenderer")
                .and_then(|c| find(c, "continuationCommand"))
                .and_then(|c| c["token"].as_str())
        })
        .map(str::to_string);

    let Some(header) = HEADERS.iter().find_map(|k| find(root, k)) else {
        return page;
    };
    page.title = text(&header["title"]);
    page.subtitle = [
        &header["straplineTextOne"],
        &header["subtitle"],
        &header["secondSubtitle"],
    ]
    .into_iter()
    .map(text)
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" • ");
    page.description = match &header["description"] {
        d if d["runs"].is_array() => text(d),
        d => find(d, "description").map(text).unwrap_or_default(),
    };
    page.artwork = artwork(&header["thumbnail"]);

    if id.starts_with("MPREb_") {
        complete_album(&mut page, header, id);
    }
    page
}

/// Baris lagu di halaman album tidak menyebut sampul, album, dan sering juga
/// penyanyinya, jadi dilengkapi dari kepala halaman.
fn complete_album(page: &mut Page, header: &Value, id: &str) {
    let artists = links(&header["straplineTextOne"], CardKind::Artist);
    for item in page.shelves.iter_mut().flat_map(|s| &mut s.items) {
        if let Item::Track(t) = item {
            t.artwork = t.artwork.take().or_else(|| page.artwork.clone());
            if t.artists.is_empty() {
                t.artists.clone_from(&artists);
            }
            if t.album.is_none() {
                t.album = Some(Link {
                    name: page.title.clone(),
                    id: Some(id.into()),
                });
            }
        }
    }
}

fn collect_shelves(v: &Value, out: &mut Vec<Shelf>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| collect_shelves(x, out)),
        Value::Object(o) => {
            for (key, value) in o {
                if SHELVES.contains(&key.as_str()) {
                    out.extend(shelf(key, value));
                } else if key == "continuationItems" || key == "musicShelfContinuation" {
                    let mut items = Vec::new();
                    collect_items(value, &mut items);
                    if !items.is_empty() {
                        out.push(Shelf {
                            title: String::new(),
                            items,
                        });
                    }
                } else {
                    collect_shelves(value, out);
                }
            }
        }
        _ => {}
    }
}

fn shelf(kind: &str, v: &Value) -> Option<Shelf> {
    let mut items = Vec::new();
    let title = match kind {
        "musicCarouselShelfRenderer" => find(&v["header"], "title").map(text),
        "gridRenderer" => find(&v["header"], "title").map(text),
        "musicCardShelfRenderer" => {
            // Kartu hasil teratas: judulnya sendiri adalah butir pertama.
            items.extend(top_result(v));
            None
        }
        _ => Some(text(&v["title"])),
    };
    collect_items(&v["contents"], &mut items);
    collect_items(&v["items"], &mut items);
    (!items.is_empty()).then(|| Shelf {
        title: title.unwrap_or_default(),
        items,
    })
}

fn collect_items(v: &Value, out: &mut Vec<Item>) {
    for entry in v
        .as_array()
        .into_iter()
        .flatten()
        .chain(v["contents"].as_array().into_iter().flatten())
    {
        let Some((key, v)) = entry.as_object().and_then(|o| o.iter().next()) else {
            continue;
        };
        out.extend(match key.as_str() {
            "musicResponsiveListItemRenderer" => list_item(v),
            "musicTwoRowItemRenderer" => two_row_item(v),
            "musicNavigationButtonRenderer" => category(v),
            _ => None,
        });
    }
}

fn top_result(v: &Value) -> Option<Item> {
    let run = &v["title"]["runs"][0];
    build(
        run,
        &run["navigationEndpoint"],
        &v["subtitle"],
        &v["thumbnail"],
        v,
    )
}

fn two_row_item(v: &Value) -> Option<Item> {
    build(
        &v["title"]["runs"][0],
        &v["navigationEndpoint"],
        &v["subtitle"],
        &v["thumbnailRenderer"],
        v,
    )
}

/// Butir yang judul dan keterangannya terpisah, bukan berbentuk kolom.
fn build(
    title: &Value,
    nav: &Value,
    subtitle: &Value,
    thumb: &Value,
    whole: &Value,
) -> Option<Item> {
    let name = title["text"].as_str()?.to_string();
    if let Some(id) = nav["watchEndpoint"]["videoId"].as_str() {
        return Some(Item::Track(Track {
            source: Source::Youtube,
            id: id.into(),
            title: name,
            artists: artists(subtitle),
            album: links(subtitle, CardKind::Album).into_iter().next(),
            duration_ms: runs(subtitle).find_map(duration).unwrap_or(0),
            artwork: artwork(thumb),
            explicit: is_explicit(whole),
        }));
    }
    let (kind, id) = target(nav)?;
    Some(Item::Card(Card {
        kind,
        id,
        params: nav["browseEndpoint"]["params"].as_str().map(str::to_string),
        title: name,
        subtitle: text(subtitle),
        artwork: artwork(thumb),
    }))
}

fn list_item(v: &Value) -> Option<Item> {
    let column =
        |i: usize| &v["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"];
    let title = &column(0)["runs"][0];
    let name = title["text"].as_str()?.to_string();
    let artwork = artwork(&v["thumbnail"]);

    let video = v["playlistItemData"]["videoId"]
        .as_str()
        .or_else(|| title["navigationEndpoint"]["watchEndpoint"]["videoId"].as_str());
    let Some(video) = video else {
        let nav = &v["navigationEndpoint"];
        let (kind, id) = target(nav)?;
        return Some(Item::Card(Card {
            kind,
            id,
            params: nav["browseEndpoint"]["params"].as_str().map(str::to_string),
            title: name,
            subtitle: text(column(1)),
            artwork,
        }));
    };
    // Lagu yang ditarik dari peredaran tetap tampil di playlist tapi tak bisa diputar.
    if v["musicItemRendererDisplayPolicy"] == "MUSIC_ITEM_RENDERER_DISPLAY_POLICY_GREY_OUT" {
        return None;
    }

    let columns = v["flexColumns"].as_array().map_or(0, Vec::len);
    let fixed = &v["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"];
    let duration_ms = runs(fixed)
        .chain((1..columns).flat_map(|i| runs(column(i))))
        .find_map(duration);
    let mut track_artists = artists(column(1));
    if track_artists.iter().all(|a| a.id.is_none())
        && let Some(artist_id) = menu_target(v, CardKind::Artist)
    {
        if let Some(first) = track_artists.first_mut() {
            first.id = Some(artist_id);
        } else {
            track_artists.push(Link {
                name: String::new(),
                id: Some(artist_id),
            });
        }
    }
    let album = (1..columns)
        .flat_map(|i| links(column(i), CardKind::Album))
        .next()
        .or_else(|| {
            menu_target(v, CardKind::Album).map(|id| Link {
                name: name.clone(),
                id: Some(id),
            })
        });
    Some(Item::Track(Track {
        source: Source::Youtube,
        id: video.into(),
        title: name,
        artists: track_artists,
        album,
        duration_ms: duration_ms.unwrap_or(0),
        artwork,
        explicit: is_explicit(v),
    }))
}

fn category(v: &Value) -> Option<Item> {
    let nav = &v["clickCommand"]["browseEndpoint"];
    Some(Item::Card(Card {
        kind: CardKind::Category,
        id: nav["browseId"].as_str()?.into(),
        params: nav["params"].as_str().map(str::to_string),
        title: text(&v["buttonText"]),
        subtitle: String::new(),
        artwork: None,
    }))
}

pub fn queue(root: &Value) -> Vec<Track> {
    let Some(panel) = find(root, "playlistPanelRenderer") else {
        return vec![];
    };
    let entries = panel["contents"].as_array().into_iter().flatten();
    entries
        .filter_map(|e| find(e, "playlistPanelVideoRenderer"))
        .filter_map(|v| {
            let title = text(&v["title"]);
            let mut track_artists = artists(&v["longBylineText"]);
            if track_artists.iter().all(|a| a.id.is_none())
                && let Some(artist_id) = menu_target(v, CardKind::Artist)
                && let Some(first) = track_artists.first_mut()
            {
                first.id = Some(artist_id);
            }
            let album = links(&v["longBylineText"], CardKind::Album)
                .into_iter()
                .next()
                .or_else(|| {
                    menu_target(v, CardKind::Album).map(|id| Link {
                        name: title.clone(),
                        id: Some(id),
                    })
                });
            Some(Track {
                source: Source::Youtube,
                id: v["videoId"].as_str()?.into(),
                title,
                artists: track_artists,
                album,
                duration_ms: runs(&v["lengthText"]).find_map(duration).unwrap_or(0),
                artwork: artwork(&v["thumbnail"]),
                explicit: is_explicit(v),
            })
        })
        .collect()
}

pub fn suggestions(root: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            Value::Object(o) => {
                for (k, v) in o {
                    if k == "searchSuggestionRenderer" {
                        out.push(text(&v["suggestion"]));
                    } else {
                        walk(v, out);
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out.retain(|s| !s.is_empty());
    out
}

/// Nilai pertama dengan nama `key`, dicari ke dalam.
fn find<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Array(a) => a.iter().find_map(|x| find(x, key)),
        Value::Object(o) => o.get(key).or_else(|| o.values().find_map(|x| find(x, key))),
        _ => None,
    }
}

fn runs(v: &Value) -> impl Iterator<Item = &str> {
    v["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["text"].as_str())
}

fn text(v: &Value) -> String {
    let joined: String = runs(v).collect();
    joined.trim().trim_end_matches('•').trim().to_string()
}

fn target(nav: &Value) -> Option<(CardKind, String)> {
    let browse = &nav["browseEndpoint"];
    let id = browse["browseId"].as_str()?;
    let page = find(browse, "pageType")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let kind = match page {
        "MUSIC_PAGE_TYPE_ALBUM" | "MUSIC_PAGE_TYPE_AUDIOBOOK" => CardKind::Album,
        "MUSIC_PAGE_TYPE_PLAYLIST" => CardKind::Playlist,
        "MUSIC_PAGE_TYPE_ARTIST" | "MUSIC_PAGE_TYPE_USER_CHANNEL" => CardKind::Artist,
        _ if id.starts_with("MPREb_") => CardKind::Album,
        _ if id.starts_with("VL") => CardKind::Playlist,
        _ if id.starts_with("UC") => CardKind::Artist,
        _ => return None,
    };
    Some((kind, id.into()))
}

fn menu_target(v: &Value, want: CardKind) -> Option<String> {
    v["menu"]["menuRenderer"]["items"]
        .as_array()?
        .iter()
        .find_map(|item| {
            let nav = &item["menuNavigationItemRenderer"]["navigationEndpoint"];
            let (kind, id) = target(nav)?;
            (kind == want).then_some(id)
        })
}

fn links(v: &Value, kind: CardKind) -> Vec<Link> {
    v["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| {
            let (k, id) = target(&r["navigationEndpoint"])?;
            (k == kind).then(|| Link {
                name: r["text"].as_str().unwrap_or("").into(),
                id: Some(id),
            })
        })
        .collect()
}

/// Penyanyi bertautan, atau teks sebelum pemisah pertama kalau tidak ada
/// tautannya.
fn artists(v: &Value) -> Vec<Link> {
    let linked = links(v, CardKind::Artist);
    if !linked.is_empty() {
        return linked;
    }
    let first: String = runs(v).take_while(|t| t.trim() != "•").collect();
    let first = first.trim();
    if first.is_empty() || duration(first).is_some() {
        return vec![];
    }
    vec![Link {
        name: first.into(),
        id: None,
    }]
}

fn is_explicit(v: &Value) -> bool {
    ["badges", "subtitleBadges"].iter().any(|k| {
        v[k].as_array()
            .into_iter()
            .flatten()
            .any(|b| find(b, "iconType").and_then(Value::as_str) == Some("MUSIC_EXPLICIT_BADGE"))
    })
}

/// Membaca "4:23", "1:02:03", atau "4.23" (pemisah bahasa Indonesia).
fn duration(s: &str) -> Option<u64> {
    let parts: Vec<&str> = s.trim().split([':', '.']).collect();
    if !(2..=3).contains(&parts.len()) || parts[1..].iter().any(|p| p.len() != 2) {
        return None;
    }
    let mut secs = 0u64;
    for p in &parts {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        secs = secs * 60 + p.parse::<u64>().ok()?;
    }
    Some(secs * 1000)
}

/// Gambar terbesar. Alamat googleusercontent memuat ukurannya sendiri, jadi
/// bisa diminta pada ukuran yang pas.
fn artwork(v: &Value) -> Option<String> {
    let list = find(v, "thumbnails")?.as_array()?;
    let best = list
        .iter()
        .max_by_key(|t| t["width"].as_u64().unwrap_or(0))?;
    let url = best["url"].as_str()?;
    if url.contains("googleusercontent.com")
        && let Some((base, _)) = url.rsplit_once("=w")
    {
        return Some(format!("{base}=w544-h544-l90-rj"));
    }
    Some(url.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn link(text: &str, id: &str, page: &str) -> Value {
        json!({ "text": text, "navigationEndpoint": { "browseEndpoint": {
            "browseId": id,
            "browseEndpointContextSupportedConfigs": {
                "browseEndpointContextMusicConfig": { "pageType": page } } } } })
    }

    fn column(runs: Value) -> Value {
        json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": runs } } })
    }

    fn song() -> Value {
        json!({ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": "vid1" },
            "thumbnail": { "thumbnails": [
                { "url": "https://yt3.googleusercontent.com/abc=w60-h60-l90-rj", "width": 60 },
                { "url": "https://yt3.googleusercontent.com/abc=w120-h120-l90-rj", "width": 120 } ] },
            "badges": [ { "musicInlineBadgeRenderer": { "icon": { "iconType": "MUSIC_EXPLICIT_BADGE" } } } ],
            "flexColumns": [
                column(json!([{ "text": "Judul" }])),
                column(json!([
                    link("Satu", "UC1", "MUSIC_PAGE_TYPE_ARTIST"), { "text": " & " },
                    link("Dua", "UC2", "MUSIC_PAGE_TYPE_ARTIST"), { "text": " • " },
                    link("Album", "MPREb_x", "MUSIC_PAGE_TYPE_ALBUM"), { "text": " • " },
                    { "text": "3:05" } ])) ] } })
    }

    #[test]
    fn baris_lagu_terurai_lengkap() {
        let root = json!({ "a": [ { "musicShelfRenderer": {
            "title": { "runs": [{ "text": "Lagu" }] }, "contents": [song()] } } ] });
        let page = page(&root, "");
        assert_eq!(page.shelves[0].title, "Lagu");
        let t = page.tracks().next().unwrap();
        assert_eq!(
            (t.id.as_str(), t.title.as_str(), t.duration_ms),
            ("vid1", "Judul", 185_000)
        );
        assert_eq!(t.artist_line(), "Satu, Dua");
        assert_eq!(t.album.as_ref().unwrap().id.as_deref(), Some("MPREb_x"));
        assert_eq!(
            t.artwork.as_deref(),
            Some("https://yt3.googleusercontent.com/abc=w544-h544-l90-rj")
        );
        assert!(t.explicit);
    }

    #[test]
    fn album_melengkapi_lagu_dari_kepala_halaman() {
        let row = json!({ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": "v" },
            "fixedColumns": [ { "musicResponsiveListItemFixedColumnRenderer": {
                "text": { "runs": [{ "text": "1.10" }] } } } ],
            "flexColumns": [ column(json!([{ "text": "Intro" }])),
                { "musicResponsiveListItemFlexColumnRenderer": { "text": {} } } ] } });
        let root = json!({
            "header": { "musicResponsiveHeaderRenderer": {
                "title": { "runs": [{ "text": "Album" }] },
                "straplineTextOne": { "runs": [ link("Band", "UC1", "MUSIC_PAGE_TYPE_ARTIST") ] },
                "thumbnail": { "thumbnails": [ { "url": "https://x/s.jpg", "width": 9 } ] } } },
            "body": { "musicShelfRenderer": { "contents": [row] } } });
        let page = page(&root, "MPREb_1");
        let t = page.tracks().next().unwrap();
        assert_eq!(t.duration_ms, 70_000);
        assert_eq!(t.artist_line(), "Band");
        assert_eq!(t.artwork.as_deref(), Some("https://x/s.jpg"));
        assert_eq!(t.album.as_ref().unwrap().name, "Album");
    }

    #[test]
    fn durasi_dibedakan_dari_teks_lain() {
        assert_eq!(duration("1:02:03"), Some(3_723_000));
        for bad in ["3,8 jt", "2024", "1:2", "a:bc", ":30", ""] {
            assert_eq!(duration(bad), None, "{bad}");
        }
    }

    #[test]
    fn tautan_menu_melengkapi_album_dan_penyanyi() {
        let row = json!({ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": "vid2" },
            "flexColumns": [
                column(json!([{ "text": "Lagu" }])),
                column(json!([{ "text": "Penyanyi Polos" }, { "text": " • " }, { "text": "3:15" }]))
            ],
            "menu": { "menuRenderer": { "items": [
                { "menuNavigationItemRenderer": { "navigationEndpoint": { "browseEndpoint": { "browseId": "MPREb_abc" } } } },
                { "menuNavigationItemRenderer": { "navigationEndpoint": { "browseEndpoint": { "browseId": "UCxyz123" } } } }
            ] } }
        } });
        let root = json!({ "musicShelfRenderer": { "contents": [row] } });
        let page = page(&root, "");
        let t = page.tracks().next().unwrap();
        assert_eq!(t.artists[0].name, "Penyanyi Polos");
        assert_eq!(t.artists[0].id.as_deref(), Some("UCxyz123"));
        assert_eq!(t.album.as_ref().unwrap().id.as_deref(), Some("MPREb_abc"));
    }

    #[test]
    fn jawaban_asing_tidak_membuat_panik() {
        for v in [
            json!(null),
            json!([]),
            json!({ "musicShelfRenderer": 3 }),
            json!({ "gridRenderer": { "items": [{}] } }),
        ] {
            assert!(page(&v, "MPREb_").shelves.is_empty());
            assert!(queue(&v).is_empty() && suggestions(&v).is_empty());
        }
    }
}
