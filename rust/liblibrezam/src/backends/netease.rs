use serde_json::Value;
use uuid::Uuid;

use crate::audio::{decode_mono, float32_le};
use crate::error::RecognitionError;
use crate::http::{execute, read_json, HttpBody, HttpClient, HttpRequest};
use crate::types::{RecognitionResult, RecognizeOptions};

const MATCH_URL: &str = "https://interface.music.163.com/api/music/audio/match";

pub(crate) fn assert_netease_options(options: &RecognizeOptions) -> Result<(), RecognitionError> {
    let proxy_url = options.netease.as_ref().map(|netease| netease.proxy_url.trim()).unwrap_or("");
    if proxy_url.is_empty() {
        return Err(RecognitionError::new(
            "netease",
            "Netease fingerprinting requires options.netease.proxy_url. This build does not include a fingerprint blob.",
        ));
    }
    let Some((scheme, rest)) = proxy_url.split_once("://") else {
        return Err(RecognitionError::new("netease", "options.netease.proxy_url must be an absolute URL"));
    };
    let scheme = scheme.to_ascii_lowercase();
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() {
        return Err(RecognitionError::new("netease", "options.netease.proxy_url must be an absolute URL"));
    }
    if scheme != "http" && scheme != "https" {
        return Err(RecognitionError::new("netease", "options.netease.proxy_url must be an http(s) URL"));
    }
    Ok(())
}

pub(crate) fn fingerprint_from_proxy(payload: &Value) -> Option<String> {
    if let Some(text) = payload.as_str() {
        let trimmed = text.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    let object = payload.as_object()?;
    for key in ["fingerprint", "rawdata", "encoded"] {
        if let Some(value) = object.get(key).and_then(Value::as_str) {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub(crate) fn result_from_proxy(payload: &Value) -> Option<Value> {
    if payload.is_array() {
        return Some(payload.clone());
    }
    if let Some(result) = payload.pointer("/data").and_then(|data| data.as_object().and_then(|data| data.get("result"))) {
        return Some(result.clone());
    }
    payload.get("result").filter(|result| result.is_array()).cloned()
}

fn map_song(result: &Value, raw: Value, include_raw: bool) -> Result<RecognitionResult, RecognitionError> {
    let song = result.get(0).and_then(|item| item.get("song"));
    let name = song.and_then(|song| song.get("name")).and_then(Value::as_str).unwrap_or("");
    if name.is_empty() {
        return Err(RecognitionError::new("netease", "Netease recognition found no match"));
    }
    let song = song.expect("name requires a song");
    let artist = song.pointer("/artists/0/name").and_then(Value::as_str).unwrap_or("");
    let album = song.pointer("/album/name").and_then(Value::as_str).unwrap_or("");
    let art = song.pointer("/album/picUrl").and_then(Value::as_str).unwrap_or("");
    let mut track = RecognitionResult::new(name, artist, album, art);
    if include_raw {
        track.raw = Some(raw);
    }
    Ok(track)
}

async fn match_fingerprint(
    fingerprint: &str,
    options: &RecognizeOptions,
    client: &dyn HttpClient,
) -> Result<Value, RecognitionError> {
    let netease = options.netease.as_ref().expect("netease options were validated");
    let session_id = netease.session_id.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
    let duration = netease.duration.unwrap_or(6).to_string();
    let algorithm = netease.algorithm_code.clone().unwrap_or_else(|| "shazam_v2".to_string());
    let times = netease.times.unwrap_or(2).to_string();
    let decrypt = netease.decrypt.clone().unwrap_or_else(|| "1".to_string());
    let response = execute(
        client,
        "netease",
        HttpRequest {
            method: "POST".to_string(),
            url: MATCH_URL.to_string(),
            headers: vec![
                ("accept".to_string(), "*/*".to_string()),
                ("accept-language".to_string(), "en-US,en;q=0.9,zh-CN;q=0.8,zh;q=0.7".to_string()),
                ("content-type".to_string(), "application/x-www-form-urlencoded; charset=UTF-8".to_string()),
                ("origin".to_string(), "chrome-extension://pgphbbekcgpfaekhcbjamjjkegcclhhd".to_string()),
                (
                    "user-agent".to_string(),
                    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/102.0.0.0 Safari/537.36".to_string(),
                ),
            ],
            body: HttpBody::Form(vec![
                ("sessionId".to_string(), session_id),
                ("algorithmCode".to_string(), algorithm),
                ("duration".to_string(), duration),
                ("rawdata".to_string(), fingerprint.to_string()),
                ("times".to_string(), times),
                ("decrypt".to_string(), decrypt),
            ]),
        },
    )
    .await?;
    let payload = read_json(&response, "netease")?;
    Ok(payload.pointer("/data/result").cloned().unwrap_or(Value::Null))
}

pub(crate) async fn recognize_netease(
    bytes: &[u8],
    options: &RecognizeOptions,
    client: &dyn HttpClient,
) -> Result<RecognitionResult, RecognitionError> {
    assert_netease_options(options)?;
    let proxy_url = options.netease.as_ref().expect("validated").proxy_url.trim().to_string();
    let samples = decode_mono(bytes, 48000, "netease")?;
    let response = execute(
        client,
        "netease",
        HttpRequest {
            method: "POST".to_string(),
            url: proxy_url,
            headers: vec![("content-type".to_string(), "application/octet-stream".to_string())],
            body: HttpBody::Bytes(float32_le(&samples)),
        },
    )
    .await?;
    if !(200..300).contains(&response.status) {
        return Err(RecognitionError::new("netease", format!("Netease proxy failed ({})", response.status)));
    }
    let text = String::from_utf8_lossy(&response.body).trim().to_string();
    if text.is_empty() {
        return Err(RecognitionError::new("netease", "Netease proxy returned an empty body"));
    }
    let payload = if text.starts_with('{') || text.starts_with('[') || text.starts_with('"') {
        serde_json::from_str(&text).map_err(|_| RecognitionError::new("netease", "Netease proxy returned invalid JSON"))?
    } else {
        Value::String(text)
    };
    if let Some(fingerprint) = fingerprint_from_proxy(&payload) {
        if !payload.is_array() {
            let result = match_fingerprint(&fingerprint, options, client).await?;
            return map_song(&result, result.clone(), options.include_raw);
        }
    }
    if let Some(result) = result_from_proxy(&payload) {
        return map_song(&result, payload, options.include_raw);
    }
    Err(RecognitionError::new(
        "netease",
        "Netease proxy response was not a fingerprint or a recognition result",
    ))
}
