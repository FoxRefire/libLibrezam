use serde_json::Value;

use crate::error::RecognitionError;
use crate::http::{execute, read_json, HttpBody, HttpClient, HttpRequest, MultipartPart};
use crate::types::{RecognitionResult, RecognizeOptions};

pub(crate) async fn recognize_audd(
    bytes: &[u8],
    options: &RecognizeOptions,
    client: &dyn HttpClient,
) -> Result<RecognitionResult, RecognitionError> {
    let token = options.audd.as_ref().map(|audd| audd.api_token.trim()).unwrap_or("");
    if token.is_empty() {
        return Err(RecognitionError::new("audd", "AudD requires options.audd.api_token"));
    }
    let endpoint = options
        .audd
        .as_ref()
        .and_then(|audd| audd.endpoint.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("https://api.audd.io/");
    let services = options
        .audd
        .as_ref()
        .and_then(|audd| audd.return_services.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("apple_music,spotify,deezer");
    let response = execute(
        client,
        "audd",
        HttpRequest {
            method: "POST".to_string(),
            url: endpoint.to_string(),
            headers: Vec::new(),
            body: HttpBody::Multipart(vec![
                MultipartPart::text("api_token", token),
                MultipartPart::text("return", services),
                MultipartPart::file("file", "audio", bytes.to_vec()),
            ]),
        },
    )
    .await?;
    let payload = read_json(&response, "audd")?;
    if payload.get("status").and_then(Value::as_str) == Some("error") {
        let message = payload
            .get("error")
            .and_then(|error| error.get("error_message"))
            .and_then(Value::as_str)
            .unwrap_or("AudD recognition failed");
        return Err(RecognitionError::new("audd", message));
    }
    let result = payload.get("result");
    let title = result.and_then(|result| result.get("title")).and_then(Value::as_str).unwrap_or("");
    if title.is_empty() {
        return Err(RecognitionError::new("audd", "AudD recognition found no match"));
    }
    let result = result.expect("title requires a result object");
    let song_link = result.get("song_link").and_then(Value::as_str).unwrap_or("");
    let mut track = RecognitionResult::new(
        title,
        result.get("artist").and_then(Value::as_str).unwrap_or(""),
        result.get("album").and_then(Value::as_str).unwrap_or(""),
        if song_link.is_empty() { String::new() } else { format!("{song_link}?thumb") },
    );
    track.apple = result.pointer("/apple_music/url").and_then(Value::as_str).map(str::to_string);
    track.deezer = result.pointer("/deezer/link").and_then(Value::as_str).map(str::to_string);
    track.spotify = result.pointer("/spotify/external_urls/spotify").and_then(Value::as_str).map(str::to_string);
    if options.include_raw {
        track.raw = Some(payload);
    }
    Ok(track)
}
