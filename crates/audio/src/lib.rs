//! Mesin audio Sonara.
//!
//! Alurnya: [`Deck`] mendekode satu lagu di utasnya sendiri dan menyamakan laju
//! cuplikannya, [`mixer::Mixer`] menggabungkan dua dek (crossfade, gapless,
//! equalizer), lalu [`Engine`] mengirim hasilnya ke perangkat suara lewat cpal.

mod deck;
mod decoder;
mod engine;
mod eq;
pub mod mixer;
mod output;
mod resample;

pub use deck::Deck;
pub use decoder::{Input, ReadSeek};
pub use engine::{Engine, Event};
pub use eq::{EQ_BANDS, EqSettings};

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("format audio tidak dikenali: {0}")]
    Unsupported(String),
    #[error("gagal membaca audio: {0}")]
    Decode(String),
    #[error("perangkat suara bermasalah: {0}")]
    Output(String),
}

pub type Result<T> = std::result::Result<T, AudioError>;
