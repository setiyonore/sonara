//! Uji terhadap layanan sungguhan. Tidak ikut jalan secara bawaan:
//! `cargo test -p sonara-core --test jaringan -- --ignored`
#![cfg(feature = "youtube")]

use std::io::Read;

use sonara_core::http::{Http, RemoteFile};
use sonara_core::lyrics;
use sonara_core::model::{Card, CardKind, Item, Page};
use sonara_core::ytmusic::{SearchFilter, YtMusic};

fn client() -> YtMusic {
    YtMusic::new(Http::new(), "id", "ID")
}

fn first_card(page: &Page, kind: CardKind) -> Card {
    page.shelves
        .iter()
        .flat_map(|s| &s.items)
        .find_map(|i| match i {
            Item::Card(c) if c.kind == kind => Some(c.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("tidak ada {kind:?}"))
}

#[test]
#[ignore = "butuh jaringan"]
fn beranda_dan_lanjutannya() {
    let yt = client();
    let home = yt.home().unwrap();
    assert!(home.tracks().count() + home.shelves.len() > 5);
    let more = yt
        .more(home.continuation.as_deref().expect("ada lanjutan"))
        .unwrap();
    assert!(!more.shelves.is_empty());
    for s in home.shelves.iter().chain(&more.shelves) {
        println!("{} ({})", s.title, s.items.len());
    }
}

#[test]
#[ignore = "butuh jaringan"]
fn jelajah_kategori() {
    let yt = client();
    let page = yt.explore().unwrap();
    let card = first_card(&page, CardKind::Category);
    println!("{} -> {:?}", card.title, card.id);
    assert!(
        !yt.browse(&card.id, card.params.as_deref())
            .unwrap()
            .shelves
            .is_empty()
    );
}

#[test]
#[ignore = "butuh jaringan"]
fn cari_lalu_buka_album_playlist_penyanyi() {
    let yt = client();
    for (filter, kind) in [
        (SearchFilter::Albums, CardKind::Album),
        (SearchFilter::Playlists, CardKind::Playlist),
        (SearchFilter::Artists, CardKind::Artist),
    ] {
        let card = first_card(&yt.search("sheila on 7", filter).unwrap(), kind);
        let page = yt.browse(&card.id, card.params.as_deref()).unwrap();
        println!(
            "{kind:?}: {} | {} | {} lagu",
            page.title,
            page.subtitle,
            page.tracks().count()
        );
        assert!(!page.title.is_empty() && page.artwork.is_some());
        let t = page.tracks().next().expect("ada lagu");
        assert!(!t.artists.is_empty() && t.artwork.is_some(), "{t:?}");
    }
    assert!(!yt.suggestions("sheil").unwrap().is_empty());
}

#[test]
#[ignore = "butuh jaringan"]
fn audio_radio_dan_lirik() {
    let yt = client();
    let page = yt
        .search("gorillaz on melancholy hill", SearchFilter::Songs)
        .unwrap();
    let t = page.tracks().next().unwrap().clone();
    let s = yt.stream(&t.id).unwrap();
    let mut file = RemoteFile::open(Http::new(), s.link.clone(), None);
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len() as u64, s.link.len);
    assert_eq!(&bytes[4..8], b"ftyp");

    assert!(yt.radio(&t.id).unwrap().len() > 10);
    let l = lyrics::fetch(&Http::new(), &t).unwrap().expect("ada lirik");
    assert!(l.lines.len() > 10);
}
