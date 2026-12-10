use std::time::{SystemTime, UNIX_EPOCH};

use md5::{Digest, Md5};
use serde_json::{Map, Value};

use crate::audio::{decode_mono, float_to_s16le, js_round};
use crate::error::RecognitionError;
use crate::http::{execute, read_json, HttpBody, HttpClient, HttpRequest};
use crate::types::{RecognitionResult, RecognizeOptions};

const ANDROID_KEY: &str = "OIlwieks28dk2k092lksi2UIkp";
const DEFAULT_ENDPOINT: &str = "https://gateway.kugou.com/fingerprint.service/v1/music_trackid_mulit";
const DEFAULT_APP_ID: i64 = 1005;
const DEFAULT_CLIENT_VERSION: i64 = 20489;

pub(crate) fn md5_hex(data: &[u8]) -> String {
    Md5::digest(data).iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn resample_16k_to_8k(pcm: &[u8]) -> Vec<u8> {
    let out_samples = pcm.len() / 4;
    let mut output = vec![0u8; out_samples * 2];
    for index in 0..out_samples {
        let first = i16::from_le_bytes([pcm[index * 4], pcm[index * 4 + 1]]);
        let second = if index * 4 + 2 < pcm.len() {
            i16::from_le_bytes([pcm[index * 4 + 2], pcm[index * 4 + 3]])
        } else {
            first
        };
        let average = js_round((f64::from(first) + f64::from(second)) / 2.0).clamp(-32768, 32767) as i16;
        output[index * 2..index * 2 + 2].copy_from_slice(&average.to_le_bytes());
    }
    output
}

pub(crate) fn device_identity() -> (String, String, String) {
    let dfid = "-".to_string();
    let mid = u128::from_str_radix(&md5_hex(dfid.as_bytes()), 16)
        .expect("md5 is 128 bits")
        .to_string();
    let uuid = md5_hex(format!("{dfid}{mid}").as_bytes());
    (dfid, mid, uuid)
}

pub(crate) fn sign_request(params: &[(String, String)], body: &[u8]) -> String {
    let mut ordered = params.to_vec();
    ordered.sort_by(|left, right| left.0.cmp(&right.0));
    let mut params_string = String::new();
    for (name, value) in &ordered {
        params_string.push_str(name);
        params_string.push('=');
        params_string.push_str(value);
    }
    let key = ANDROID_KEY.as_bytes();
    let mut data = Vec::with_capacity(key.len() * 2 + params_string.len() + body.len());
    data.extend_from_slice(key);
    data.extend_from_slice(params_string.as_bytes());
    data.extend_from_slice(body);
    data.extend_from_slice(key);
    md5_hex(&data)
}

fn string<'a>(item: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    item.get(key).and_then(Value::as_str)
}

fn album_name(item: &Map<String, Value>) -> String {
    let mut album = item.get("album");
    if let Some(Value::Array(values)) = album {
        album = values.first();
    }
    match album {
        Some(Value::String(name)) => name.clone(),
        Some(Value::Object(record)) => string(record, "albumname")
            .or_else(|| string(record, "album_name"))
            .or_else(|| string(record, "name"))
            .or_else(|| string(item, "album_name"))
            .unwrap_or("")
            .to_string(),
        _ => string(item, "album_name").unwrap_or("").to_string(),
    }
}

fn map_item(item: &Map<String, Value>) -> Option<RecognitionResult> {
    let base_name = string(item, "songname").or_else(|| string(item, "song_name")).unwrap_or("");
    if base_name.is_empty() {
        return None;
    }
    let suffix = string(item, "songNameSuffix").or_else(|| string(item, "song_name_suffix")).unwrap_or("");
    let title = if suffix.is_empty() { base_name.to_string() } else { format!("{base_name} ({suffix})") };
    let joined = item
        .get("authors")
        .and_then(Value::as_array)
        .map(|authors| {
            authors
                .iter()
                .filter_map(|author| {
                    let author = author.as_object()?;
                    let name = string(author, "name").or_else(|| string(author, "author_name"))?;
                    (!name.is_empty()).then(|| name.to_string())
                })
                .collect::<Vec<_>>()
                .join("、")
        })
        .unwrap_or_default();
    let artist = if let Some(name) = string(item, "singername").or_else(|| string(item, "singer_name")) {
        name.to_string()
    } else {
        joined
    };
    let art = string(item, "union_cover").unwrap_or("").replace("{size}", "400");
    Some(RecognitionResult::new(title, artist, album_name(item), art))
}

fn items_of(response: &Value) -> Vec<&Map<String, Value>> {
    let Some(data) = response.get("data") else { return Vec::new() };
    if let Some(list) = data.as_array() {
        return list.iter().filter_map(Value::as_object).collect();
    }
    if let Some(record) = data.as_object() {
        for key in ["list", "songs"] {
            if let Some(list) = record.get(key).and_then(Value::as_array) {
                return list.iter().filter_map(Value::as_object).collect();
            }
        }
    }
    Vec::new()
}

pub(crate) async fn recognize_kugou(
    bytes: &[u8],
    options: &RecognizeOptions,
    client: &dyn HttpClient,
) -> Result<RecognitionResult, RecognitionError> {
    let pcm = resample_16k_to_8k(&float_to_s16le(&decode_mono(bytes, 16000, "kugou")?));
    if pcm.is_empty() {
        return Err(RecognitionError::new("kugou", "Kugou recognition found no match"));
    }
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_millis()).unwrap_or(0);
    let (dfid, mid, uuid) = device_identity();
    let app_id = options.kugou.as_ref().and_then(|kugou| kugou.app_id).unwrap_or(DEFAULT_APP_ID);
    let client_version = options.kugou.as_ref().and_then(|kugou| kugou.client_version).unwrap_or(DEFAULT_CLIENT_VERSION);
    let params = vec![
        ("dfid".to_string(), dfid),
        ("mid".to_string(), mid.clone()),
        ("uuid".to_string(), uuid),
        ("appid".to_string(), app_id.to_string()),
        ("clientver".to_string(), client_version.to_string()),
        ("clienttime".to_string(), (now_ms / 1000).to_string()),
        ("fpid".to_string(), now_ms.to_string()),
        ("area_code".to_string(), "1".to_string()),
        ("include_unpublish".to_string(), "1".to_string()),
        ("useid".to_string(), "0".to_string()),
        ("multi_result".to_string(), "1".to_string()),
    ];
    let signature = sign_request(&params, &pcm);
    let mut query = String::new();
    for (name, value) in &params {
        if !query.is_empty() {
            query.push('&');
        }
        query.push_str(name);
        query.push('=');
        query.push_str(value);
    }
    query.push_str("&signature=");
    query.push_str(&signature);
    let endpoint = options
        .kugou
        .as_ref()
        .and_then(|kugou| kugou.endpoint.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_ENDPOINT);
    let response = execute(
        client,
        "kugou",
        HttpRequest {
            method: "POST".to_string(),
            url: format!("{endpoint}?{query}"),
            headers: vec![
                ("content-type".to_string(), "application/octet-stream".to_string()),
                ("dfid".to_string(), "-".to_string()),
                ("mid".to_string(), mid),
                ("clienttime".to_string(), (now_ms / 1000).to_string()),
                ("kg-rc".to_string(), "1".to_string()),
                ("kg-thash".to_string(), "5d816a0".to_string()),
                ("kg-rec".to_string(), "1".to_string()),
                ("kg-rf".to_string(), "B9EDA08A64250DEFFBCADDEE00F8F25F".to_string()),
            ],
            body: HttpBody::Bytes(pcm),
        },
    )
    .await?;
    if !(200..300).contains(&response.status) {
        return Err(RecognitionError::new("kugou", format!("Kugou recognition failed ({})", response.status)));
    }
    let payload = read_json(&response, "kugou")?;
    let song = items_of(&payload).into_iter().find_map(map_item);
    let status = payload.get("status").and_then(Value::as_i64).or_else(|| payload.get("status").and_then(Value::as_u64).map(|value| value as i64));
    if status != Some(1) || song.is_none() {
        let message = payload.get("error_msg").and_then(Value::as_str).or_else(|| payload.get("msg").and_then(Value::as_str)).unwrap_or("Kugou recognition found no match");
        return Err(RecognitionError::new("kugou", message));
    }
    let mut song = song.expect("checked");
    if options.include_raw {
        song.raw = Some(payload);
    }
    Ok(song)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_id_matches_the_md5_bigint() {
        let (_dfid, mid, _uuid) = device_identity();
        assert_eq!(mid, "68358509610070717889884130747296293671");
        let params = vec![("b".to_string(), "2".to_string()), ("a".to_string(), "1".to_string())];
        let body = [1u8, 2];
        let mut expected_bytes = ANDROID_KEY.as_bytes().to_vec();
        expected_bytes.extend_from_slice(b"a=1b=2");
        expected_bytes.extend_from_slice(&body);
        expected_bytes.extend_from_slice(ANDROID_KEY.as_bytes());
        assert_eq!(sign_request(&params, &body), md5_hex(&expected_bytes));
    }
}
