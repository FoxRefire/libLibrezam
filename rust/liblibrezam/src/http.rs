#[cfg(test)]
use std::collections::VecDeque;
#[cfg(test)]
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::Value;

use crate::error::{backend_label, RecognitionError};

#[derive(Debug, Clone)]
pub struct MultipartPart {
    pub name: String,
    pub filename: Option<String>,
    pub content_type: Option<String>,
    pub text: Option<String>,
    pub bytes: Option<Vec<u8>>,
}

impl MultipartPart {
    pub fn text(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            filename: None,
            content_type: None,
            text: Some(value.into()),
            bytes: None,
        }
    }

    pub fn file(name: impl Into<String>, filename: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            filename: Some(filename.into()),
            content_type: Some("application/octet-stream".to_string()),
            text: None,
            bytes: Some(bytes),
        }
    }
}

#[derive(Debug, Clone)]
pub enum HttpBody {
    Empty,
    Bytes(Vec<u8>),
    Text(String),
    Form(Vec<(String, String)>),
    Multipart(Vec<MultipartPart>),
}

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: HttpBody,
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn json(status: u16, value: Value) -> Self {
        Self {
            status,
            body: value.to_string().into_bytes(),
        }
    }
}

#[async_trait]
pub trait HttpClient: Send + Sync {
    async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, String>;
}

pub struct ReqwestClient {
    client: reqwest::Client,
}

impl ReqwestClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }
}

impl Default for ReqwestClient {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl HttpClient for ReqwestClient {
    async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        let method = request
            .method
            .parse::<reqwest::Method>()
            .map_err(|error| error.to_string())?;
        let mut builder = self.client.request(method, &request.url);
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }
        builder = match request.body {
            HttpBody::Empty => builder,
            HttpBody::Bytes(bytes) => builder.body(bytes),
            HttpBody::Text(text) => builder.body(text),
            HttpBody::Form(fields) => {
                let encoded = serde_urlencoded::to_string(fields).map_err(|error| error.to_string())?;
                builder.body(encoded)
            }
            HttpBody::Multipart(parts) => {
                let mut form = reqwest::multipart::Form::new();
                for part in parts {
                    if let Some(text) = part.text {
                        form = form.text(part.name, text);
                        continue;
                    }
                    let bytes = part.bytes.unwrap_or_default();
                    let mut file = reqwest::multipart::Part::bytes(bytes);
                    if let Some(filename) = part.filename {
                        file = file.file_name(filename);
                    }
                    if let Some(content_type) = part.content_type {
                        file = file.mime_str(&content_type).map_err(|error| error.to_string())?;
                    }
                    form = form.part(part.name, file);
                }
                builder.multipart(form)
            }
        };
        let response = builder.send().await.map_err(|error| error.to_string())?;
        let status = response.status().as_u16();
        let body = response.bytes().await.map_err(|error| error.to_string())?.to_vec();
        Ok(HttpResponse { status, body })
    }
}

pub(crate) fn read_json(response: &HttpResponse, backend: &str) -> Result<Value, RecognitionError> {
    if !(200..300).contains(&response.status) {
        return Err(RecognitionError::new(
            backend,
            format!("{} recognition failed ({})", backend_label(backend), response.status),
        ));
    }
    let text = String::from_utf8_lossy(&response.body);
    let mut trimmed = text.trim().to_string();
    if trimmed.starts_with("?(") && trimmed.ends_with(')') {
        trimmed = trimmed[2..trimmed.len() - 1].to_string();
    }
    serde_json::from_str(&trimmed).map_err(|_| {
        RecognitionError::new(backend, format!("{} returned invalid JSON", backend_label(backend)))
    })
}

pub(crate) async fn execute(
    client: &dyn HttpClient,
    backend: &str,
    request: HttpRequest,
) -> Result<HttpResponse, RecognitionError> {
    client.execute(request).await.map_err(|error| {
        RecognitionError::new(
            backend,
            format!("{} request failed: {error}", backend_label(backend)),
        )
    })
}

#[cfg(test)]
pub(crate) struct ScriptedClient {
    responses: Mutex<VecDeque<HttpResponse>>,
    pub requests: Mutex<Vec<HttpRequest>>,
}

#[cfg(test)]
impl ScriptedClient {
    pub(crate) fn new(responses: Vec<HttpResponse>) -> Arc<Self> {
        Arc::new(Self {
            responses: Mutex::new(VecDeque::from(responses)),
            requests: Mutex::new(Vec::new()),
        })
    }
}

#[cfg(test)]
#[async_trait]
impl HttpClient for ScriptedClient {
    async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        self.requests.lock().expect("request log").push(request);
        self.responses
            .lock()
            .expect("scripted responses")
            .pop_front()
            .ok_or_else(|| "no scripted response".to_string())
    }
}
