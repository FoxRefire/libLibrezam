use std::sync::Arc;

use crate::backends::acr::recognize_acr;
use crate::backends::audd::recognize_audd;
use crate::backends::kugou::recognize_kugou;
use crate::backends::netease::{assert_netease_options, recognize_netease};
use crate::backends::shazam::recognize_shazam;
use crate::backends::tencent::recognize_tencent;
use crate::error::RecognitionError;
use crate::http::{HttpClient, ReqwestClient};
use crate::streaming::add_stream_links;
use crate::types::{AudioInput, IntoAudio, RecognitionResult, RecognizeOptions, BACKENDS};

#[derive(Clone, Copy)]
enum Backend {
    Shazam,
    Audd,
    Acr,
    Tencent,
    Netease,
    Kugou,
}

impl Backend {
    fn as_str(self) -> &'static str {
        match self {
            Self::Shazam => "shazam",
            Self::Audd => "audd",
            Self::Acr => "acr",
            Self::Tencent => "tencent",
            Self::Netease => "netease",
            Self::Kugou => "kugou",
        }
    }
}

pub fn resolve_backend(backend: &str) -> Result<&'static str, RecognitionError> {
    Ok(parse_backend(backend)?.as_str())
}

fn parse_backend(backend: &str) -> Result<Backend, RecognitionError> {
    let resolved = match backend.trim().to_ascii_lowercase().as_str() {
        "shazam" => Backend::Shazam,
        "audd" => Backend::Audd,
        "acr" | "acrcloud" => Backend::Acr,
        "tencent" | "qq" | "qqmusic" => Backend::Tencent,
        "netease" | "ncm" => Backend::Netease,
        "kugou" | "kg" => Backend::Kugou,
        _ => {
            return Err(RecognitionError::new(
                backend,
                format!(r#"Unknown backend "{backend}". Expected one of: {}."#, BACKENDS.join(", ")),
            ))
        }
    };
    Ok(resolved)
}

fn validate(backend: Backend, options: &RecognizeOptions) -> Result<(), RecognitionError> {
    if backend.as_str() == "audd" && options.audd.as_ref().map(|audd| audd.api_token.trim().is_empty()).unwrap_or(true) {
        return Err(RecognitionError::new("audd", "AudD requires options.audd.api_token"));
    }
    if backend.as_str() == "acr" {
        let acr = options.acr.as_ref();
        let ready = acr.map(|acr| !acr.host.trim().is_empty() && !acr.access_key.trim().is_empty() && !acr.access_secret.trim().is_empty()).unwrap_or(false);
        if !ready {
            return Err(RecognitionError::new(
                "acr",
                "ACRCloud requires options.acr.host, options.acr.access_key, and options.acr.access_secret. This library does not include default ACR credentials.",
            ));
        }
    }
    if backend.as_str() == "netease" {
        assert_netease_options(options)?;
    }
    Ok(())
}

fn load_audio(audio: AudioInput, backend: &str) -> Result<(Vec<u8>, Option<std::path::PathBuf>), RecognitionError> {
    match audio {
        AudioInput::Bytes(bytes) => Ok((bytes, None)),
        AudioInput::Path(path) => {
            let bytes = std::fs::read(&path).map_err(|error| {
                RecognitionError::new(backend, format!("Failed to read audio: {error}"))
            })?;
            Ok((bytes, Some(path)))
        }
    }
}

/// Recognize music in `audio` with one Librezam backend.
///
/// A string or path is read from the filesystem. `Vec<u8>` and `&[u8]` are the
/// file bytes. Shazam fingerprints are produced by songrec-lib. Netease fingerprints
/// are produced by `netease.proxy_url` only; this crate does not embed a blob.
pub async fn recognize(
    audio: impl IntoAudio,
    backend: &str,
    options: &RecognizeOptions,
) -> Result<RecognitionResult, RecognitionError> {
    let name = parse_backend(backend)?;
    validate(name, options)?;
    let (bytes, path) = load_audio(audio.into_audio(), name.as_str())?;
    if bytes.is_empty() {
        return Err(RecognitionError::new(name.as_str(), "Audio is empty"));
    }
    let owned_client: Arc<dyn HttpClient>;
    let client: &dyn HttpClient = if let Some(http) = &options.http {
        http.as_ref()
    } else {
        owned_client = Arc::new(ReqwestClient::new());
        owned_client.as_ref()
    };
    let mut track = match name {
        Backend::Shazam => recognize_shazam(&bytes, path.as_deref(), options, client).await?,
        Backend::Audd => recognize_audd(&bytes, options, client).await?,
        Backend::Acr => recognize_acr(&bytes, options, client).await?,
        Backend::Tencent => recognize_tencent(&bytes, options, client).await?,
        Backend::Netease => recognize_netease(&bytes, options, client).await?,
        Backend::Kugou => recognize_kugou(&bytes, options, client).await?,
    };
    if options.streaming_links {
        add_stream_links(&mut track);
    }
    track.backend = name.as_str().to_string();
    Ok(track)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::backends::kugou::{device_identity, sign_request};
    use crate::http::{HttpBody, ScriptedClient};
    use crate::types::{AcrOptions, AuddOptions, KugouOptions, MatchMode, NeteaseOptions, ShazamOptions, TencentOptions};

    fn wav_bytes(samples: &[i16], rate: u32) -> Vec<u8> {
        let mut data = Vec::new();
        for sample in samples {
            data.extend_from_slice(&sample.to_le_bytes());
        }
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&1u16.to_le_bytes());
        fmt.extend_from_slice(&rate.to_le_bytes());
        fmt.extend_from_slice(&(rate * 2).to_le_bytes());
        fmt.extend_from_slice(&2u16.to_le_bytes());
        fmt.extend_from_slice(&16u16.to_le_bytes());
        let mut body = Vec::new();
        body.extend_from_slice(b"fmt ");
        body.extend_from_slice(&(fmt.len() as u32).to_le_bytes());
        body.extend_from_slice(&fmt);
        body.extend_from_slice(b"data");
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(&data);
        let mut wav = b"RIFF".to_vec();
        wav.extend_from_slice(&((4 + body.len()) as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(&body);
        wav
    }

    fn options_with(client: Arc<ScriptedClient>) -> RecognizeOptions {
        RecognizeOptions {
            http: Some(client),
            streaming_links: false,
            ..RecognizeOptions::default()
        }
    }

    #[test]
    fn aliases_and_unknown_backends() {
        assert_eq!(resolve_backend("QQMusic").unwrap(), "tencent");
        assert_eq!(resolve_backend(" ncm ").unwrap(), "netease");
        let error = resolve_backend("spotify").unwrap_err();
        assert_eq!(error.backend, "spotify");
    }

    #[tokio::test]
    async fn rejects_empty_audio_and_missing_proxy() {
        let error = recognize(Vec::<u8>::new(), "audd", &RecognizeOptions {
            audd: Some(AuddOptions::new("token")),
            ..RecognizeOptions::default()
        }).await.unwrap_err();
        assert_eq!(error.backend, "audd");
        assert!(recognize(b"x".as_slice(), "acr", &RecognizeOptions::default()).await.is_err());
        let mut netease = NeteaseOptions::new("ftp://example.com/fp");
        let error = recognize(b"x".as_slice(), "netease", &RecognizeOptions {
            netease: Some(netease),
            ..RecognizeOptions::default()
        }).await.unwrap_err();
        assert!(error.message.contains("http(s)"));
        netease = NeteaseOptions::new("/relative");
        let error = recognize(b"x".as_slice(), "netease", &RecognizeOptions {
            netease: Some(netease),
            ..RecognizeOptions::default()
        }).await.unwrap_err();
        assert!(error.message.contains("absolute"));
    }

    #[tokio::test]
    async fn audd_keeps_direct_links_when_search_links_are_off() {
        let http = ScriptedClient::new(vec![crate::http::HttpResponse::json(200, json!({
            "status": "success",
            "result": {
                "title": "Audd Song",
                "artist": "A",
                "album": "B",
                "song_link": "https://audd/song",
                "spotify": { "external_urls": { "spotify": "https://open.spotify.com/track/1" } }
            }
        }))]);
        let mut options = options_with(http.clone());
        options.audd = Some(AuddOptions::new("token"));
        let result = recognize(b"audio".as_slice(), "audd", &options).await.unwrap();
        assert_eq!(result.title, "Audd Song");
        assert_eq!(result.art, "https://audd/song?thumb");
        assert_eq!(result.spotify.as_deref(), Some("https://open.spotify.com/track/1"));
        assert!(result.youtube.is_none());
        let request = &http.requests.lock().unwrap()[0];
        let HttpBody::Multipart(parts) = &request.body else { panic!("multipart") };
        assert!(parts.iter().any(|part| part.name == "api_token" && part.text.as_deref() == Some("token")));
    }

    #[tokio::test]
    async fn acr_humming_builds_external_links() {
        let http = ScriptedClient::new(vec![crate::http::HttpResponse::json(200, json!({
            "status": { "msg": "success" },
            "metadata": { "humming": [{
                "title": "Hum",
                "artists": [{ "name": "H" }],
                "album": { "name": "Ha" },
                "external_metadata": { "youtube": { "vid": "yt" } }
            }] }
        }))]);
        let mut options = options_with(http.clone());
        let mut acr = AcrOptions::new("https://identify.example/root", "key", "secret");
        acr.mode = Some(MatchMode::Humming);
        options.acr = Some(acr);
        let result = recognize(b"audio".as_slice(), "acrcloud", &options).await.unwrap();
        assert_eq!(result.youtube.as_deref(), Some("https://www.youtube.com/watch?v=yt"));
        assert!(http.requests.lock().unwrap()[0].url.starts_with("https://identify.example/root/v1/identify"));
    }

    #[tokio::test]
    async fn tencent_falls_back_to_humming() {
        let http = ScriptedClient::new(vec![
            crate::http::HttpResponse::json(200, json!({"message": "not_match", "songlist": []})),
            crate::http::HttpResponse::json(200, json!({"songlist": [{
                "songname": "6Z2S",
                "singername": "6Z2S",
                "albumname": "6Z2S",
                "albummid": "MID"
            }]})),
        ]);
        let mut options = options_with(http.clone());
        options.tencent = Some(TencentOptions { mode: Some(MatchMode::Both), endpoint: None });
        let result = recognize(wav_bytes(&[0, 1000, -1000, 0], 8000), "qq", &options).await.unwrap();
        assert_eq!(result.title, "青");
        assert!(result.art.contains("MID"));
        let requests = http.requests.lock().unwrap();
        assert!(requests[0].url.contains("fpType=5"));
        assert!(requests[1].url.contains("fpType=4"));
    }

    #[tokio::test]
    async fn netease_proxy_fingerprint_then_finished_result() {
        let song = json!({"data": {"result": [{"song": {"name": "Proxy", "artists": [{"name": "N"}], "album": {"name": "Al", "picUrl": "https://pic"}}}]}});
        let http = ScriptedClient::new(vec![
            crate::http::HttpResponse::json(200, json!({"fingerprint": "abc"})),
            crate::http::HttpResponse::json(200, song),
        ]);
        let mut options = options_with(http.clone());
        options.include_raw = true;
        options.netease = Some(NeteaseOptions::new("https://proxy.example/fp"));
        let result = recognize(wav_bytes(&[0, 0, 0, 0], 48000), "netease", &options).await.unwrap();
        assert_eq!(result.title, "Proxy");
        assert_eq!(result.art, "https://pic");
        let requests = http.requests.lock().unwrap();
        assert_eq!(requests[0].headers.iter().any(|(name, value)| name == "content-type" && value == "application/octet-stream"), true);
        let HttpBody::Bytes(pcm) = &requests[0].body else { panic!("pcm") };
        assert_eq!(pcm.len() % 4, 0);
        assert!(!pcm.is_empty());
        let HttpBody::Form(fields) = &requests[1].body else { panic!("form") };
        assert!(fields.iter().any(|(key, value)| key == "rawdata" && value == "abc"));
        assert!(fields.iter().any(|(key, value)| key == "algorithmCode" && value == "shazam_v2"));

        let done = ScriptedClient::new(vec![crate::http::HttpResponse::json(200, json!([
            {"song": {"name": "Done", "artists": [{"name": "D"}], "album": {}}}
        ]))]);
        let mut finished_options = options_with(done);
        finished_options.netease = Some(NeteaseOptions::new("https://proxy.example/full"));
        let finished = recognize(wav_bytes(&[0], 48000), "ncm", &finished_options).await.unwrap();
        assert_eq!(finished.title, "Done");
    }

    #[tokio::test]
    async fn kugou_signs_the_downsampled_pcm() {
        let http = ScriptedClient::new(vec![crate::http::HttpResponse::json(200, json!({
            "status": 1,
            "data": [{
                "songname": "Track",
                "songNameSuffix": "Live",
                "authors": [{ "author_name": "One" }, { "name": "Two" }],
                "album": { "name": "Record" },
                "union_cover": "https://img/{size}/cover.jpg"
            }]
        }))]);
        let mut options = options_with(http.clone());
        options.kugou = Some(KugouOptions {
            endpoint: Some("https://kugou.example/fp".to_string()),
            ..KugouOptions::default()
        });
        let result = recognize(wav_bytes(&[0, 1, 2, 3], 16000), "kg", &options).await.unwrap();
        assert_eq!(result.title, "Track (Live)");
        assert_eq!(result.artist, "One、Two");
        assert_eq!(result.album, "Record");
        assert_eq!(result.art, "https://img/400/cover.jpg");
        let request = &http.requests.lock().unwrap()[0];
        let HttpBody::Bytes(body) = &request.body else { panic!("body") };
        let (_dfid, mid, _uuid) = device_identity();
        assert!(request.url.contains(&format!("mid={mid}")));
        let query = request.url.split_once('?').unwrap().1;
        let mut params = Vec::new();
        for pair in query.split('&') {
            let Some((key, value)) = pair.split_once('=') else { continue };
            if key != "signature" {
                params.push((key.to_string(), value.to_string()));
            }
        }
        let signature = query.split("signature=").nth(1).unwrap();
        assert_eq!(signature, sign_request(&params, body));
    }

    #[tokio::test]
    async fn shazam_uses_songrec_and_the_requested_locale() {
        let http = ScriptedClient::new(vec![crate::http::HttpResponse::json(200, json!({
            "matches": [{ "id": "1" }],
            "track": {
                "title": "Song",
                "subtitle": "Artist",
                "share": { "image": "https://example/art.jpg" },
                "sections": [{ "type": "SONG", "metadata": [{ "title": "Album", "text": "LP" }] }]
            }
        }))]);
        let mut options = options_with(http.clone());
        options.streaming_links = true;
        options.shazam = ShazamOptions {
            language: Some("ja-JP".to_string()),
            country: None,
            timezone: Some("Asia/Tokyo".to_string()),
        };
        let mut samples = Vec::with_capacity(3 * 16000);
        for index in 0..(3 * 16000) {
            samples.push(if index % 2 == 0 { 1000 } else { -1000 });
        }
        let result = recognize(wav_bytes(&samples, 16000), "shazam", &options).await.unwrap();
        assert_eq!(result.backend, "shazam");
        assert_eq!(result.album, "LP");
        assert_eq!(result.art, "https://example/art.jpg");
        assert!(result.spotify.as_deref().unwrap().contains("Song%20Artist"));
        assert_eq!(result.lrclib.as_deref(), Some("https://lrclib.net/search/Song%20Artist"));
        let request = &http.requests.lock().unwrap()[0];
        assert!(request.url.contains("/ja/JP/iphone/"));
        let HttpBody::Text(body) = &request.body else { panic!("json") };
        assert!(body.contains("Asia/Tokyo"));
        assert!(body.contains("data:audio/vnd.shazam.sig;base64,"));
    }
}
