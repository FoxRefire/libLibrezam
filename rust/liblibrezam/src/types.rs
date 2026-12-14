use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use serde_json::Value;

use crate::http::HttpClient;

pub const BACKENDS: &[&str] = &["shazam", "audd", "acr", "tencent", "netease", "kugou"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    Original,
    Humming,
    Both,
}

impl MatchMode {
    pub fn parse(mode: &str, backend: &str) -> Result<Self, crate::error::RecognitionError> {
        match mode {
            "original" => Ok(Self::Original),
            "humming" => Ok(Self::Humming),
            "both" => Ok(Self::Both),
            _ => Err(crate::error::RecognitionError::new(
                backend,
                format!(r#"Unsupported mode "{mode}". Use "original", "humming", or "both"."#),
            )),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ShazamOptions {
    /// Metadata language. `ja` and `ja-JP` are both accepted.
    /// A region in `language` becomes the storefront when `country` is omitted.
    pub language: Option<String>,
    /// Storefront country. Default `US`, unless `language` includes a region.
    pub country: Option<String>,
    /// IANA timezone sent with the recognition request. Default `Europe/Paris`.
    pub timezone: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuddOptions {
    pub api_token: String,
    pub endpoint: Option<String>,
    /// Comma-separated extra services. Sent as AudD's `return` field.
    pub return_services: Option<String>,
}

impl AuddOptions {
    pub fn new(api_token: impl Into<String>) -> Self {
        Self {
            api_token: api_token.into(),
            endpoint: None,
            return_services: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AcrOptions {
    pub host: String,
    pub access_key: String,
    pub access_secret: String,
    pub mode: Option<MatchMode>,
}

impl AcrOptions {
    pub fn new(
        host: impl Into<String>,
        access_key: impl Into<String>,
        access_secret: impl Into<String>,
    ) -> Self {
        Self {
            host: host.into(),
            access_key: access_key.into(),
            access_secret: access_secret.into(),
            mode: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TencentOptions {
    pub mode: Option<MatchMode>,
    pub endpoint: Option<String>,
}

/// Preprocessing proxy for Netease. This crate has no fingerprint blob and no local encoder.
#[derive(Debug, Clone)]
pub struct NeteaseOptions {
    pub proxy_url: String,
    pub duration: Option<u64>,
    pub session_id: Option<String>,
    pub algorithm_code: Option<String>,
    pub times: Option<u64>,
    pub decrypt: Option<String>,
}

impl NeteaseOptions {
    pub fn new(proxy_url: impl Into<String>) -> Self {
        Self {
            proxy_url: proxy_url.into(),
            duration: None,
            session_id: None,
            algorithm_code: None,
            times: None,
            decrypt: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct KugouOptions {
    pub endpoint: Option<String>,
    pub app_id: Option<i64>,
    pub client_version: Option<i64>,
}

#[derive(Clone)]
pub enum AudioInput {
    Path(PathBuf),
    Bytes(Vec<u8>),
}

pub trait IntoAudio {
    fn into_audio(self) -> AudioInput;
}

impl IntoAudio for AudioInput {
    fn into_audio(self) -> AudioInput {
        self
    }
}

impl IntoAudio for PathBuf {
    fn into_audio(self) -> AudioInput {
        AudioInput::Path(self)
    }
}

impl IntoAudio for &std::path::Path {
    fn into_audio(self) -> AudioInput {
        AudioInput::Path(self.to_path_buf())
    }
}

impl IntoAudio for String {
    fn into_audio(self) -> AudioInput {
        AudioInput::Path(PathBuf::from(self))
    }
}

impl IntoAudio for &str {
    fn into_audio(self) -> AudioInput {
        AudioInput::Path(PathBuf::from(self))
    }
}

impl IntoAudio for Vec<u8> {
    fn into_audio(self) -> AudioInput {
        AudioInput::Bytes(self)
    }
}

impl IntoAudio for &[u8] {
    fn into_audio(self) -> AudioInput {
        AudioInput::Bytes(self.to_vec())
    }
}

pub struct RecognizeOptions {
    pub streaming_links: bool,
    pub include_raw: bool,
    pub shazam: ShazamOptions,
    pub audd: Option<AuddOptions>,
    pub acr: Option<AcrOptions>,
    pub tencent: Option<TencentOptions>,
    pub netease: Option<NeteaseOptions>,
    pub kugou: Option<KugouOptions>,
    /// Replacement HTTP client. The default client is `reqwest` with rustls.
    pub http: Option<Arc<dyn HttpClient>>,
}

impl Default for RecognizeOptions {
    fn default() -> Self {
        Self {
            streaming_links: true,
            include_raw: false,
            shazam: ShazamOptions::default(),
            audd: None,
            acr: None,
            tencent: None,
            netease: None,
            kugou: None,
            http: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RecognitionResult {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art: String,
    pub backend: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apple: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deezer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spotify: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub youtube: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub youtube_music: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kkbox: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soundcloud: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tidal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub beatport: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub qq_music: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub netease_music: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub google_search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duckduckgo_search: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub musicbrainz: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lrclib: Option<String>,
}

impl RecognitionResult {
    pub(crate) fn new(title: impl Into<String>, artist: impl Into<String>, album: impl Into<String>, art: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            artist: artist.into(),
            album: album.into(),
            art: art.into(),
            backend: String::new(),
            raw: None,
            apple: None,
            deezer: None,
            spotify: None,
            youtube: None,
            youtube_music: None,
            kkbox: None,
            soundcloud: None,
            tidal: None,
            beatport: None,
            qq_music: None,
            netease_music: None,
            google_search: None,
            duckduckgo_search: None,
            musicbrainz: None,
            lrclib: None,
        }
    }
}
