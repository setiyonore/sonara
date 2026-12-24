//! Inti Sonara yang tidak bergantung pada antarmuka maupun perangkat suara.

pub mod db;
pub mod http;
pub mod local;
pub mod lyrics;
pub mod model;
pub mod queue;
pub mod updater;
#[cfg(feature = "youtube")]
pub mod ytmusic;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("jaringan bermasalah: {0}")]
    Network(String),
    #[error("server menolak permintaan (HTTP {0})")]
    Refused(u16),
    #[error("jawaban server tidak dikenali: {0}")]
    Parse(String),
    #[error("lagu tidak bisa diputar: {0}")]
    Unplayable(String),
    #[error("penyimpanan bermasalah: {0}")]
    Storage(#[from] rusqlite::Error),
    #[error("berkas bermasalah: {0}")]
    Io(#[from] std::io::Error),
    #[error("data rusak: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;
