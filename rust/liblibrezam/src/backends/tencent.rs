use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde_json::Value;

use crate::audio::{decode_mono, float_to_s16le};
use crate::error::RecognitionError;
use crate::http::{execute, read_json, HttpBody, HttpClient, HttpRequest};
use crate::types::{MatchMode, RecognitionResult, RecognizeOptions};

const DEFAULT_ENDPOINT: &str = "https://c6.y.qq.com/youtu/humming/search";

pub(crate) fn decode_text(value: Option<&str>) -> String {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return String::new();
    };
    match base64::engine::general_purpose::STANDARD.decode(value) {
        Ok(bytes) => String::from_utf8(bytes).unwrap_or_else(|_| value.to_string()),
        Err(_) => value.to_string(),
    }
}

fn matched(response: &Value) -> bool {
    response
        .pointer("/songlist/0/songname")
        .and_then(Value::as_str)
        .map(|name| !name.is_empty())
        .unwrap_or(false)
}

async fn make_request(
    pcm: &[u8],
    session_id: u128,
    fp_type: u8,
    endpoint: &str,
    client: &dyn HttpClient,
) -> Result<Value, RecognitionError> {
    let url = format!("{endpoint}?sessionid={session_id}&recognizetype=1&fpType={fp_type}");
    let response = execute(
        client,
        "tencent",
        HttpRequest {
            method: "POST".to_string(),
            url,
            headers: vec![("content-type".to_string(), "text/plain;charset=UTF-8".to_string())],
            body: HttpBody::Text(base64::engine::general_purpose::STANDARD.encode(pcm)),
        },
    )
    .await?;
    read_json(&response, "tencent")
}

pub(crate) async fn recognize_tencent(
    bytes: &[u8],
    options: &RecognizeOptions,
    client: &dyn HttpClient,
) -> Result<RecognitionResult, RecognitionError> {
    let mode = options.tencent.as_ref().and_then(|tencent| tencent.mode).unwrap_or(MatchMode::Both);
    let endpoint = options
        .tencent
        .as_ref()
        .and_then(|tencent| tencent.endpoint.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_ENDPOINT);
    let pcm = float_to_s16le(&decode_mono(bytes, 8000, "tencent")?);
    let session_id = SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_millis()).unwrap_or(0);
    let mut response = match mode {
        MatchMode::Humming => make_request(&pcm, session_id, 4, endpoint, client).await?,
        MatchMode::Original | MatchMode::Both => make_request(&pcm, session_id, 5, endpoint, client).await?,
    };
    if mode == MatchMode::Both && response.get("message").and_then(Value::as_str) == Some("not_match") {
        response = make_request(&pcm, session_id, 4, endpoint, client).await?;
    }
    if !matched(&response) {
        return Err(RecognitionError::new("tencent", "Tencent recognition found no match"));
    }
    let song = response.pointer("/songlist/0").cloned().unwrap_or(Value::Null);
    let album_mid = song.get("albummid").and_then(Value::as_str).unwrap_or("");
    let mut track = RecognitionResult::new(
        decode_text(song.get("songname").and_then(Value::as_str)),
        decode_text(song.get("singername").and_then(Value::as_str)),
        decode_text(song.get("albumname").and_then(Value::as_str)),
        if album_mid.is_empty() {
            String::new()
        } else {
            format!("https://y.gtimg.cn/music/photo_new/T002R300x300M000{album_mid}.jpg")
        },
    );
    if options.include_raw {
        track.raw = Some(response);
    }
    Ok(track)
}
