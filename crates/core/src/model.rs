use serde::{Deserialize, Serialize};

/// Nama yang bisa dibuka halamannya kalau `id` terisi.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Link {
    pub name: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Youtube,
    Local,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub source: Source,
    /// ID video untuk YouTube, atau path berkas untuk lagu lokal.
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artists: Vec<Link>,
    #[serde(default)]
    pub album: Option<Link>,
    /// Nol kalau belum diketahui.
    #[serde(default)]
    pub duration_ms: u64,
    /// URL sampul. Lagu lokal memakai skema `art:` dengan path berkasnya.
    #[serde(default)]
    pub artwork: Option<String>,
    #[serde(default)]
    pub explicit: bool,
}

impl Track {
    /// Kunci unik lintas sumber, dipakai di basis data.
    pub fn key(&self) -> String {
        match self.source {
            Source::Youtube => format!("yt:{}", self.id),
            Source::Local => format!("local:{}", self.id),
        }
    }

    pub fn artist_line(&self) -> String {
        self.artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CardKind {
    Album,
    Playlist,
    Artist,
    Category,
}

/// Kotak di rak yang membuka halaman lain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Card {
    pub kind: CardKind,
    pub id: String,
    pub params: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub artwork: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Item {
    Track(Track),
    Card(Card),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Shelf {
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Page {
    pub title: String,
    pub subtitle: String,
    pub description: String,
    pub artwork: Option<String>,
    pub shelves: Vec<Shelf>,
    /// Token untuk memuat lanjutan halaman.
    pub continuation: Option<String>,
}

impl Page {
    pub fn tracks(&self) -> impl Iterator<Item = &Track> {
        self.shelves
            .iter()
            .flat_map(|s| &s.items)
            .filter_map(|i| match i {
                Item::Track(t) => Some(t),
                Item::Card(_) => None,
            })
    }
}
