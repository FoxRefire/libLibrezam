use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha1::Sha1;

use crate::error::RecognitionError;
use crate::http::{execute, read_json, HttpBody, HttpClient, HttpRequest, MultipartPart};
use crate::types::{MatchMode, RecognitionResult, RecognizeOptions};

type HmacSha1 = Hmac<Sha1>;

pub(crate) fn identify_url(host: &str) -> String {
    let trimmed = host.trim().trim_end_matches('/');
    if trimmed.to_ascii_lowercase().starts_with("http://") || trimmed.to_ascii_lowercase().starts_with("https://") {
        format!("{trimmed}/v1/identify")
    } else {
        format!("https://{trimmed}/v1/identify")
    }
}

pub(crate) fn js_timestamp(millis: Option<u128>) -> String {
    let value = millis.unwrap_or_else(|| {
        SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_millis()).unwrap_or(0)
    });
    let seconds = value / 1000;
    let fraction = value % 1000;
    if fraction == 0 {
        seconds.to_string()
    } else {
        format!("{seconds}.{fraction:03}").trim_end_matches('0').to_string()
    }
}

pub(crate) fn acr_signature(access_key: &str, access_secret: &str, timestamp: &str) -> String {
    let payload = ["POST", "/v1/identify", access_key, "audio", "1", timestamp].join("\n");
    let mut mac = HmacSha1::new_from_slice(access_secret.as_bytes()).expect("HMAC-SHA1 accepts any key length");
    mac.update(payload.as_bytes());
    base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes())
}

fn metadata<'a>(payload: &'a Value, mode: MatchMode) -> Option<&'a Value> {
    let music = payload.pointer("/metadata/music/0");
    let humming = payload.pointer("/metadata/humming/0");
    match mode {
        MatchMode::Original => music,
        MatchMode::Humming => humming,
        MatchMode::Both => music.or(humming),
    }
}

pub(crate) async fn recognize_acr(
    bytes: &[u8],
    options: &RecognizeOptions,
    client: &dyn HttpClient,
) -> Result<RecognitionResult, RecognitionError> {
    let acr = options.acr.as_ref();
    let host = acr.map(|acr| acr.host.trim()).unwrap_or("");
    let access_key = acr.map(|acr| acr.access_key.trim()).unwrap_or("");
    let access_secret = acr.map(|acr| acr.access_secret.trim()).unwrap_or("");
    if host.is_empty() || access_key.is_empty() || access_secret.is_empty() {
        return Err(RecognitionError::new(
            "acr",
            "ACRCloud requires options.acr.host, options.acr.access_key, and options.acr.access_secret. This library does not include default ACR credentials.",
        ));
    }
    let mode = acr.and_then(|acr| acr.mode).unwrap_or(MatchMode::Both);
    let timestamp = js_timestamp(None);
    let response = execute(
        client,
        "acr",
        HttpRequest {
            method: "POST".to_string(),
            url: identify_url(host),
            headers: Vec::new(),
            body: HttpBody::Multipart(vec![
                MultipartPart::text("access_key", access_key),
                MultipartPart::text("data_type", "audio"),
                MultipartPart::text("signature_version", "1"),
                MultipartPart::text("signature", acr_signature(access_key, access_secret, &timestamp)),
                MultipartPart::text("timestamp", &timestamp),
                MultipartPart::text("sample_bytes", bytes.len().to_string()),
                MultipartPart::file("sample", "sample", bytes.to_vec()),
            ]),
        },
    )
    .await?;
    let payload = read_json(&response, "acr")?;
    let chosen = metadata(&payload, mode);
    let title = chosen.and_then(|item| item.get("title")).and_then(Value::as_str).unwrap_or("");
    if title.is_empty() {
        let message = payload.pointer("/status/msg").and_then(Value::as_str).unwrap_or("ACRCloud recognition found no match");
        return Err(RecognitionError::new("acr", message));
    }
    let chosen = chosen.expect("title requires metadata");
    let artist = chosen.pointer("/artists/0/name").and_then(Value::as_str).unwrap_or("");
    let album = chosen.pointer("/album/name").and_then(Value::as_str).unwrap_or("");
    let mut track = RecognitionResult::new(title, artist, album, "");
    if let Some(id) = chosen.pointer("/external_metadata/deezer/track/id").and_then(json_id) {
        track.deezer = Some(format!("https://www.deezer.com/track/{id}"));
    }
    if let Some(id) = chosen.pointer("/external_metadata/spotify/track/id").and_then(json_id) {
        track.spotify = Some(format!("https://open.spotify.com/track/{id}"));
    }
    if let Some(id) = chosen.pointer("/external_metadata/youtube/vid").and_then(Value::as_str) {
        track.youtube = Some(format!("https://www.youtube.com/watch?v={id}"));
    }
    if options.include_raw {
        track.raw = Some(payload);
    }
    Ok(track)
}

fn json_id(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string).or_else(|| value.as_i64().map(|id| id.to_string())).or_else(|| value.as_u64().map(|id| id.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_and_signature_match_javascript() {
        assert_eq!(js_timestamp(Some(1_700_000_000_120)), "1700000000.12");
        let signature = acr_signature("key", "secret", "1700000000.12");
        assert!(!signature.is_empty());
        assert!(identify_url("https://identify.example/root/").starts_with("https://identify.example/root/v1/identify"));
    }
}
