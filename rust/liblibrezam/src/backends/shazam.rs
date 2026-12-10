use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::audio::shazam_signature;
use crate::error::RecognitionError;
use crate::http::{execute, read_json, HttpBody, HttpClient, HttpRequest};
use crate::streaming::encode_uri_component;
use crate::types::{RecognitionResult, RecognizeOptions};

pub(crate) fn resolve_locale(options: &RecognizeOptions) -> Result<(String, String), RecognitionError> {
    let supplied_language = options.shazam.language.as_deref().unwrap_or("");
    let mut language = supplied_language.trim();
    if language.is_empty() {
        language = "en";
    }
    let mut country = options.shazam.country.as_deref().unwrap_or("").trim().to_string();
    let parts: Vec<&str> = language.split(|character| character == '-' || character == '_').collect();
    let mut language_owned = language.to_string();
    if parts.len() > 1 {
        language_owned = parts[0].to_string();
        if country.is_empty() && !parts[1].is_empty() {
            country = parts[1].to_string();
        }
    }
    if !is_language(&language_owned) {
        return Err(RecognitionError::new(
            "shazam",
            format!(r#"Invalid Shazam language "{}""#, options.shazam.language.as_deref().unwrap_or("")),
        ));
    }
    if country.is_empty() {
        country = "US".to_string();
    }
    if !is_country(&country) {
        let shown = options.shazam.country.as_deref().filter(|value| !value.is_empty()).unwrap_or(&country);
        return Err(RecognitionError::new("shazam", format!(r#"Invalid Shazam country "{shown}""#)));
    }
    Ok((language_owned.to_lowercase(), country.to_uppercase()))
}

fn is_language(value: &str) -> bool {
    let length = value.chars().count();
    (2..=8).contains(&length) && value.chars().all(|character| character.is_ascii_alphabetic())
}

fn is_country(value: &str) -> bool {
    value.chars().count() == 2 && value.chars().all(|character| character.is_ascii_alphabetic())
}

fn object(value: &Value) -> Option<&Map<String, Value>> {
    value.as_object()
}

fn string<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    map.get(key).and_then(Value::as_str)
}

fn first_uri(actions: Option<&Value>) -> Option<String> {
    let actions = actions?.as_array()?;
    actions.iter().find_map(|action| {
        action.as_object().and_then(|map| string(map, "uri").map(str::to_string))
    })
}

fn assign(links: &mut Map<String, Value>, label: &str, uri: Option<String>) {
    let Some(uri) = uri.filter(|uri| uri.starts_with("http")) else {
        return;
    };
    let name = label.to_uppercase();
    let key = if name.contains("APPLE") {
        "apple"
    } else if name.contains("SPOTIFY") {
        "spotify"
    } else if name.contains("DEEZER") {
        "deezer"
    } else if name.contains("YOUTUBE") {
        "youtube"
    } else {
        return;
    };
    links.entry(key).or_insert(Value::String(uri));
}

fn links_from_track(track: &Map<String, Value>) -> Map<String, Value> {
    let mut links = Map::new();
    let hub = track.get("hub").and_then(Value::as_object);
    let providers = track.get("providers").and_then(Value::as_array).or_else(|| {
        hub.and_then(|hub| hub.get("providers")).and_then(Value::as_array)
    });
    if let Some(providers) = providers {
        for provider in providers {
            let Some(provider) = provider.as_object() else { continue };
            let label = string(provider, "type").or_else(|| string(provider, "caption")).unwrap_or("");
            assign(&mut links, label, first_uri(provider.get("actions")));
        }
    }
    if let Some(options) = hub.and_then(|hub| hub.get("options")).and_then(Value::as_array) {
        for option in options {
            let Some(option) = option.as_object() else { continue };
            let label = string(option, "providername").or_else(|| string(option, "type")).unwrap_or("");
            assign(&mut links, label, first_uri(option.get("actions")));
        }
    }
    if let Some(sections) = track.get("sections").and_then(Value::as_array) {
        for section in sections {
            let Some(section) = section.as_object() else { continue };
            if let Some(youtube) = string(section, "youtubeurl").or_else(|| string(section, "youtube_url")) {
                if !youtube.is_empty() {
                    links.entry("youtube").or_insert(Value::String(youtube.to_string()));
                }
            }
        }
    }
    links
}

fn album_of(track: &Map<String, Value>) -> String {
    let Some(sections) = track.get("sections").and_then(Value::as_array) else {
        return String::new();
    };
    let section = sections.iter().find_map(|section| {
        let section = section.as_object()?;
        (string(section, "type") == Some("SONG")).then_some(section)
    }).or_else(|| sections.first().and_then(Value::as_object));
    let Some(section) = section else { return String::new() };
    let Some(metadata) = section.get("metadata").and_then(Value::as_array) else {
        return String::new();
    };
    for item in metadata {
        let Some(item) = item.as_object() else { continue };
        if string(item, "title") == Some("Album") {
            return string(item, "text").unwrap_or("").to_string();
        }
    }
    metadata.first().and_then(Value::as_object).and_then(|item| string(item, "text")).unwrap_or("").to_string()
}

fn track_from_payload(payload: Value, include_raw: bool) -> Result<RecognitionResult, RecognitionError> {
    let matches = payload.get("matches").and_then(Value::as_array);
    let track = payload.get("track").and_then(object);
    let title = track.and_then(|track| string(track, "title")).unwrap_or("");
    if matches.map(Vec::is_empty).unwrap_or(true) || title.is_empty() {
        return Err(RecognitionError::new("shazam", "Shazam recognition found no match"));
    }
    let track = track.expect("title requires a track object");
    let share = track.get("share").and_then(object);
    let images = track.get("images").and_then(object);
    let art = share.and_then(|share| string(share, "image"))
        .or_else(|| images.and_then(|images| string(images, "coverart")))
        .unwrap_or("")
        .to_string();
    let links = links_from_track(track);
    let mut result = RecognitionResult::new(title, string(track, "subtitle").unwrap_or(""), album_of(track), art);
    result.apple = links.get("apple").and_then(Value::as_str).map(str::to_string);
    result.deezer = links.get("deezer").and_then(Value::as_str).map(str::to_string);
    result.spotify = links.get("spotify").and_then(Value::as_str).map(str::to_string);
    result.youtube = links.get("youtube").and_then(Value::as_str).map(str::to_string);
    if include_raw {
        result.raw = Some(payload);
    }
    Ok(result)
}

pub(crate) async fn recognize_shazam(
    bytes: &[u8],
    path: Option<&Path>,
    options: &RecognizeOptions,
    client: &dyn HttpClient,
) -> Result<RecognitionResult, RecognitionError> {
    let (language, country) = resolve_locale(options)?;
    let timezone = options
        .shazam
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Europe/Paris");
    let signature = shazam_signature(bytes, path)?;
    let uri = signature.encode_to_uri().map_err(|error| {
        RecognitionError::new("shazam", format!("Failed to generate a Shazam signature: {error}"))
    })?;
    if signature.sample_rate_hz == 0 {
        return Err(RecognitionError::new("shazam", "Failed to generate a Shazam signature"));
    }
    let sample_ms = (f64::from(signature.number_samples) / f64::from(signature.sample_rate_hz) * 1000.0).round() as u64;
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|duration| duration.as_millis() as u64).unwrap_or(0);
    let uuid_1 = Uuid::new_v4().to_string().to_uppercase();
    let uuid_2 = Uuid::new_v4().to_string().to_uppercase();
    let mut url = format!(
        "https://amp.shazam.com/discovery/v5/{language}/{country}/iphone/-/tag/{uuid_1}/{uuid_2}?"
    );
    let query = [
        ("sync", "true"),
        ("webv3", "true"),
        ("sampling", "true"),
        ("connected", ""),
        ("shazamapiversion", "v3"),
        ("sharehub", "true"),
        ("hubv5minorversion", "v5.1"),
        ("hidelb", "true"),
        ("video", "v3"),
    ];
    for (index, (key, value)) in query.iter().enumerate() {
        if index > 0 {
            url.push('&');
        }
        url.push_str(key);
        url.push('=');
        url.push_str(&encode_uri_component(value));
    }
    let body = json!({
        "timezone": timezone,
        "signature": { "uri": uri, "samplems": sample_ms },
        "timestamp": timestamp,
        "context": {},
        "geolocation": {}
    });
    let response = execute(client, "shazam", HttpRequest {
        method: "POST".to_string(),
        url,
        headers: vec![
            ("X-Shazam-Platform".to_string(), "IPHONE".to_string()),
            ("X-Shazam-AppVersion".to_string(), "14.1.0".to_string()),
            ("Accept".to_string(), "*/*".to_string()),
            ("Content-Type".to_string(), "application/json".to_string()),
            ("Accept-Language".to_string(), language),
            ("User-Agent".to_string(), "Shazam/3685 CFNetwork/1197 Darwin/20.0.0".to_string()),
        ],
        body: HttpBody::Text(body.to_string()),
    }).await?;
    track_from_payload(read_json(&response, "shazam")?, options.include_raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ShazamOptions;

    #[test]
    fn locale_defaults_and_regions() {
        let mut options = RecognizeOptions::default();
        assert_eq!(resolve_locale(&options).unwrap(), ("en".to_string(), "US".to_string()));
        options.shazam = ShazamOptions { language: Some("ja-JP".to_string()), country: None, timezone: None };
        assert_eq!(resolve_locale(&options).unwrap(), ("ja".to_string(), "JP".to_string()));
        options.shazam.country = Some("fr".to_string());
        assert_eq!(resolve_locale(&options).unwrap(), ("ja".to_string(), "FR".to_string()));
        options.shazam.language = Some("1".to_string());
        options.shazam.country = None;
        assert!(resolve_locale(&options).is_err());
    }
}
