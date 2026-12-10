//! C ABI for Android NDK and other native callers.
//!
//! Build it with `--features c-api`. `build-android.sh` does that and links
//! with the NDK clang.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use serde::Deserialize;

use crate::recognize::recognize;
use crate::types::{
    AcrOptions, AuddOptions, KugouOptions, MatchMode, NeteaseOptions, RecognizeOptions,
    ShazamOptions, TencentOptions,
};

const OK: i32 = 0;
const ERR_INVALID: i32 = -1;
const ERR_RECOGNITION: i32 = -2;
const ERR_PANIC: i32 = -3;

#[derive(Debug, Deserialize)]
struct OptionsJson {
    #[serde(default = "default_true")]
    streaming_links: bool,
    #[serde(default)]
    include_raw: bool,
    #[serde(default)]
    shazam: ShazamJson,
    audd: Option<AuddJson>,
    acr: Option<AcrJson>,
    tencent: Option<TencentJson>,
    netease: Option<NeteaseJson>,
    kugou: Option<KugouJson>,
}

#[derive(Debug, Default, Deserialize)]
struct ShazamJson {
    language: Option<String>,
    country: Option<String>,
    timezone: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AuddJson {
    api_token: String,
    endpoint: Option<String>,
    return_services: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AcrJson {
    host: String,
    access_key: String,
    access_secret: String,
    mode: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct TencentJson {
    mode: Option<String>,
    endpoint: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NeteaseJson {
    proxy_url: String,
    duration: Option<u64>,
    session_id: Option<String>,
    algorithm_code: Option<String>,
    times: Option<u64>,
    decrypt: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct KugouJson {
    endpoint: Option<String>,
    app_id: Option<i64>,
    client_version: Option<i64>,
}

fn default_true() -> bool {
    true
}

fn none_if_empty(value: Option<String>) -> Option<String> {
    value.filter(|item| !item.trim().is_empty())
}

fn parse_mode(mode: Option<String>, backend: &str) -> Result<Option<MatchMode>, String> {
    let Some(mode) = none_if_empty(mode) else {
        return Ok(None);
    };
    MatchMode::parse(&mode, backend)
        .map(Some)
        .map_err(|error| error.message)
}

fn options_from_json(json: &str) -> Result<RecognizeOptions, String> {
    let parsed: OptionsJson = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut options = RecognizeOptions {
        streaming_links: parsed.streaming_links,
        include_raw: parsed.include_raw,
        shazam: ShazamOptions {
            language: none_if_empty(parsed.shazam.language),
            country: none_if_empty(parsed.shazam.country),
            timezone: none_if_empty(parsed.shazam.timezone),
        },
        ..RecognizeOptions::default()
    };
    if let Some(audd) = parsed.audd {
        options.audd = Some(AuddOptions {
            api_token: audd.api_token,
            endpoint: none_if_empty(audd.endpoint),
            return_services: none_if_empty(audd.return_services),
        });
    }
    if let Some(acr) = parsed.acr {
        options.acr = Some(AcrOptions {
            host: acr.host,
            access_key: acr.access_key,
            access_secret: acr.access_secret,
            mode: parse_mode(acr.mode, "acr")?,
        });
    }
    if let Some(tencent) = parsed.tencent {
        options.tencent = Some(TencentOptions {
            mode: parse_mode(tencent.mode, "tencent")?,
            endpoint: none_if_empty(tencent.endpoint),
        });
    }
    if let Some(netease) = parsed.netease {
        options.netease = Some(NeteaseOptions {
            proxy_url: netease.proxy_url,
            duration: netease.duration,
            session_id: none_if_empty(netease.session_id),
            algorithm_code: none_if_empty(netease.algorithm_code),
            times: netease.times,
            decrypt: none_if_empty(netease.decrypt),
        });
    }
    if let Some(kugou) = parsed.kugou {
        options.kugou = Some(KugouOptions {
            endpoint: none_if_empty(kugou.endpoint),
            app_id: kugou.app_id,
            client_version: kugou.client_version,
        });
    }
    Ok(options)
}

fn c_string(value: impl Into<String>) -> Result<CString, ()> {
    CString::new(value.into().replace('\0', "")).map_err(|_| ())
}

unsafe fn store_string(slot: *mut *mut c_char, value: impl Into<String>) -> Result<(), i32> {
    if slot.is_null() {
        return Ok(());
    }
    let text = c_string(value).map_err(|_| ERR_INVALID)?;
    unsafe {
        *slot = text.into_raw();
    }
    Ok(())
}

unsafe fn clear_outputs(out_json: *mut *mut c_char, out_error: *mut *mut c_char) {
    if !out_json.is_null() {
        unsafe { *out_json = ptr::null_mut() };
    }
    if !out_error.is_null() {
        unsafe { *out_error = ptr::null_mut() };
    }
}

fn read_c_str<'a>(ptr: *const c_char) -> Result<Option<&'a str>, ()> {
    if ptr.is_null() {
        return Ok(None);
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map(Some)
        .map_err(|_| ())
}

fn run_recognize(
    bytes: Vec<u8>,
    backend: String,
    options: RecognizeOptions,
) -> Result<String, String> {
    let joined = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        let result = runtime
            .block_on(recognize(bytes, &backend, &options))
            .map_err(|error| error.message)?;
        serde_json::to_string(&result).map_err(|error| error.to_string())
    })
    .join();
    match joined {
        Ok(result) => result,
        Err(payload) => Err(panic_message(payload)),
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_string();
    }
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    "recognition panicked".to_string()
}

/// Recognize audio and return JSON.
///
/// `audio` is the file bytes (WAV, MP3, FLAC, Ogg, AAC, and the other formats
/// the Rust API accepts). `options_json` is a JSON object or NULL for defaults.
/// On success `*out_json` is a newly allocated UTF-8 string. On failure
/// `*out_error` is set when it is non-NULL. Free both with
/// [`liblibrezam_string_free`].
///
/// Return codes: `0` success, `-1` invalid input, `-2` recognition error,
/// `-3` internal panic.
///
/// # Safety
///
/// Pointers must be NULL or valid for the length given. `backend` and
/// `options_json` must be NUL-terminated when non-NULL. `out_json` and
/// `out_error` must be NULL or point to writable pointers.
#[no_mangle]
pub unsafe extern "C" fn liblibrezam_recognize(
    audio: *const u8,
    audio_len: usize,
    backend: *const c_char,
    options_json: *const c_char,
    out_json: *mut *mut c_char,
    out_error: *mut *mut c_char,
) -> i32 {
    let outcome = catch_unwind(AssertUnwindSafe(|| unsafe {
        recognize_inner(audio, audio_len, backend, options_json, out_json, out_error)
    }));
    match outcome {
        Ok(code) => code,
        Err(payload) => {
            unsafe {
                clear_outputs(out_json, out_error);
                let _ = store_string(out_error, panic_message(payload));
            }
            ERR_PANIC
        }
    }
}

unsafe fn recognize_inner(
    audio: *const u8,
    audio_len: usize,
    backend: *const c_char,
    options_json: *const c_char,
    out_json: *mut *mut c_char,
    out_error: *mut *mut c_char,
) -> i32 {
    unsafe { clear_outputs(out_json, out_error) };
    if out_json.is_null() {
        return ERR_INVALID;
    }
    if audio.is_null() && audio_len != 0 {
        unsafe {
            let _ = store_string(out_error, "audio pointer is null");
        }
        return ERR_INVALID;
    }
    let backend = match read_c_str(backend) {
        Ok(Some(backend)) if !backend.trim().is_empty() => backend.to_string(),
        _ => {
            unsafe {
                let _ = store_string(out_error, "backend is required");
            }
            return ERR_INVALID;
        }
    };
    let options = match read_c_str(options_json) {
        Ok(None) => RecognizeOptions::default(),
        Ok(Some(json)) if json.trim().is_empty() => RecognizeOptions::default(),
        Ok(Some(json)) => match options_from_json(json) {
            Ok(options) => options,
            Err(error) => {
                unsafe {
                    let _ = store_string(out_error, error);
                }
                return ERR_INVALID;
            }
        },
        Err(()) => {
            unsafe {
                let _ = store_string(out_error, "options_json is not UTF-8");
            }
            return ERR_INVALID;
        }
    };
    let bytes = if audio_len == 0 {
        Vec::new()
    } else {
        unsafe { std::slice::from_raw_parts(audio, audio_len).to_vec() }
    };
    match run_recognize(bytes, backend, options) {
        Ok(json) => match unsafe { store_string(out_json, json) } {
            Ok(()) => OK,
            Err(code) => code,
        },
        Err(error) => {
            unsafe {
                let _ = store_string(out_error, error);
            }
            ERR_RECOGNITION
        }
    }
}

/// Free a string returned by [`liblibrezam_recognize`].
///
/// # Safety
///
/// `ptr` must be NULL or a pointer previously returned in `out_json` or
/// `out_error`, and it must not be freed twice.
#[no_mangle]
pub unsafe extern "C" fn liblibrezam_string_free(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    drop(unsafe { CString::from_raw(ptr) });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_backend_options() {
        let options = options_from_json(
            r#"{"streaming_links":false,"include_raw":true,"shazam":{"language":"ja","country":"JP"},"audd":{"api_token":"token"},"acr":{"host":"h","access_key":"k","access_secret":"s","mode":"humming"},"tencent":{"mode":"original"},"netease":{"proxy_url":"https://example.test/fp"},"kugou":{"app_id":100}}"#,
        )
        .unwrap();
        assert!(!options.streaming_links);
        assert!(options.include_raw);
        assert_eq!(options.shazam.language.as_deref(), Some("ja"));
        assert_eq!(options.shazam.country.as_deref(), Some("JP"));
        assert_eq!(options.audd.unwrap().api_token, "token");
        assert_eq!(options.acr.unwrap().mode, Some(MatchMode::Humming));
        assert_eq!(options.tencent.unwrap().mode, Some(MatchMode::Original));
        assert_eq!(
            options.netease.unwrap().proxy_url,
            "https://example.test/fp"
        );
        assert_eq!(options.kugou.unwrap().app_id, Some(100));
    }

    #[test]
    fn rejects_a_missing_backend() {
        let mut json = ptr::null_mut();
        let mut error = ptr::null_mut();
        let code = unsafe {
            liblibrezam_recognize(
                ptr::null(),
                0,
                ptr::null(),
                ptr::null(),
                &mut json,
                &mut error,
            )
        };
        assert_eq!(code, ERR_INVALID);
        assert!(json.is_null());
        let message = unsafe { CStr::from_ptr(error) }.to_string_lossy();
        assert!(message.contains("backend"));
        unsafe { liblibrezam_string_free(error) };
    }

    #[test]
    fn empty_audio_is_a_recognition_error() {
        let backend = CString::new("shazam").unwrap();
        let mut json = ptr::null_mut();
        let mut error = ptr::null_mut();
        let code = unsafe {
            liblibrezam_recognize(
                ptr::null(),
                0,
                backend.as_ptr(),
                ptr::null(),
                &mut json,
                &mut error,
            )
        };
        assert_eq!(code, ERR_RECOGNITION);
        assert!(json.is_null());
        let message = unsafe { CStr::from_ptr(error) }.to_string_lossy();
        assert!(message.contains("empty"));
        unsafe { liblibrezam_string_free(error) };
        unsafe { liblibrezam_string_free(ptr::null_mut()) };
    }
}
