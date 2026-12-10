use std::fmt;

const BACKEND_LABELS: &[(&str, &str)] = &[
    ("shazam", "Shazam"),
    ("audd", "AudD"),
    ("acr", "ACRCloud"),
    ("tencent", "Tencent"),
    ("netease", "Netease"),
    ("kugou", "Kugou"),
];

pub fn backend_label(backend: &str) -> &str {
    BACKEND_LABELS
        .iter()
        .find(|(name, _)| *name == backend)
        .map(|(_, label)| *label)
        .unwrap_or(backend)
}

#[derive(Debug)]
pub struct RecognitionError {
    pub backend: String,
    pub message: String,
}

impl RecognitionError {
    pub fn new(backend: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            backend: backend.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for RecognitionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for RecognitionError {}
