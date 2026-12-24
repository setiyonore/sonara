use serde::Serialize;

/// Galat yang dikirim ke antarmuka. `kind` dipakai untuk memilih teks yang
/// diterjemahkan, `message` untuk rinciannya.
#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub kind: &'static str,
    pub message: String,
}

impl Failure {
    pub fn new(kind: &'static str, message: impl ToString) -> Self {
        Self {
            kind,
            message: message.to_string(),
        }
    }
}

impl From<sonara_core::Error> for Failure {
    fn from(e: sonara_core::Error) -> Self {
        use sonara_core::Error as E;
        let kind = match &e {
            E::Network(_) | E::Refused(_) => "network",
            E::Parse(_) | E::Json(_) => "parse",
            E::Unplayable(_) => "unplayable",
            E::Storage(_) | E::Io(_) => "storage",
        };
        Self::new(kind, e)
    }
}

impl From<sonara_audio::AudioError> for Failure {
    fn from(e: sonara_audio::AudioError) -> Self {
        Self::new("audio", e)
    }
}

pub type Reply<T> = Result<T, Failure>;
