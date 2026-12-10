//! Normalized music recognition for the Librezam backends.
//!
//! Shazam signatures come from songrec-lib. Netease
//! fingerprinting uses a preprocessing proxy and does not include a
//! proprietary blob.

mod audio;
mod backends;
mod error;
#[cfg(feature = "c-api")]
mod ffi;
mod http;
mod recognize;
mod streaming;
mod types;

pub use error::RecognitionError;
pub use http::{HttpBody, HttpClient, HttpRequest, HttpResponse, MultipartPart};
pub use recognize::{recognize, resolve_backend};
pub use streaming::{StreamingProvider, STREAMING_PROVIDERS};
pub use types::{
    AcrOptions, AuddOptions, AudioInput, IntoAudio, KugouOptions, MatchMode, NeteaseOptions,
    RecognitionResult, RecognizeOptions, ShazamOptions, TencentOptions, BACKENDS,
};
