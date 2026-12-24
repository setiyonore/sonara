use serde::{Deserialize, Serialize};
use sonara_audio::EqSettings;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// `system`, `dark`, atau `light`.
    pub theme: String,
    pub accent: String,
    /// Efek kaca buram. Dimatikan untuk perangkat lemah.
    pub glass: bool,
    pub reduce_motion: bool,
    /// `id` atau `en`.
    pub language: String,
    pub region: String,
    pub crossfade: f32,
    pub normalize: bool,
    /// Melanjutkan dengan lagu serupa setelah antrean habis.
    pub autoplay: bool,
    pub eq_enabled: bool,
    pub eq_gains: [f32; 10],
    pub volume: f32,
    pub music_dirs: Vec<String>,
    /// Memeriksa pembaruan rilis GitHub secara otomatis saat aplikasi dibuka.
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            accent: "jingga".into(),
            glass: true,
            reduce_motion: false,
            language: "id".into(),
            region: "ID".into(),
            crossfade: 0.0,
            normalize: true,
            autoplay: true,
            eq_enabled: false,
            eq_gains: [0.0; 10],
            volume: 1.0,
            music_dirs: vec![],
            check_updates: true,
        }
    }
}

impl Settings {
    pub fn eq(&self) -> EqSettings {
        EqSettings {
            enabled: self.eq_enabled,
            gains: self.eq_gains,
        }
    }
}
