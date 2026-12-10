# liblibrezam

[日本語](README_JA.md)

A Rust library that sends audio to each Librezam backend (Shazam, AudD, ACRCloud, Tencent, Netease, and Kugou) and returns recognition results in the same shape. It returns the same fields as the TypeScript package.

Shazam fingerprints are built by [songrec-lib](https://lib.rs/crates/songrec-lib). This crate sends the HTTP request to Shazam itself, so language, country, and timezone can be set.

Audio is a file path or the raw bytes of the file. `recognize` is async and needs a tokio runtime.

```rust
use liblibrezam::{recognize, RecognizeOptions, ShazamOptions};

let mut options = RecognizeOptions::default();
options.shazam = ShazamOptions {
    language: Some("ja".into()),
    country: Some("JP".into()),
    timezone: None,
};
let result = recognize("./clip.wav", "shazam", &options).await?;
result.title
result.artist
result.album
result.spotify
```

`result` always has `title`, `artist`, `album`, `art`, and `backend`. Fields for which the API returned a direct track link use that link. Empty streaming services are filled in with a search URL. Set `streaming_links: false` when search URLs are not wanted.

## Backends

| Name | Aliases | Required options |
| --- | --- | --- |
| `shazam` | | `shazam.language`, `shazam.country`, `shazam.timezone` |
| `audd` | | `audd.api_token` |
| `acr` | `acrcloud` | `acr.host`, `acr.access_key`, `acr.access_secret`, `acr.mode` |
| `tencent` | `qq`, `qqmusic` | `tencent.mode` |
| `netease` | `ncm` | `netease.proxy_url` |
| `kugou` | `kg` | |

`MatchMode` is `Original` (the source recording), `Humming`, and `Both`. The default is `Both`, which prefers a match against the source recording. On Tencent, the source recording is `fpType=5` and humming is `fpType=4`. `Both` switches to humming only when the source recording returns `not_match`.

Shazam's `language` is the language of the result metadata. `ja` or `ja-JP` can be passed. If a region is included and `country` is omitted, that region becomes the storefront code. The defaults are `en` / `US`. The default `timezone` is `Europe/Paris`.

The HTTP client can be replaced with `RecognizeOptions.http`. The default is reqwest with rustls.

## Netease

Creating a fingerprint requires a proprietary blob. This crate includes neither the blob nor a local encoder. Pass only the URL of a preprocessing proxy.

```rust
options.netease = Some(NeteaseOptions::new("https://example.com/api"));
recognize(audio, "netease", &options).await?;
```

The library sends 48 kHz mono little-endian float32 PCM to the proxy as `application/octet-stream`. The proxy returns one of the following:

- A fingerprint string, or `{ "fingerprint": "..." }` (`rawdata` / `encoded` are also accepted)
- An array of recognition results, in the same shape as an existing full proxy

When a fingerprint is returned, this library calls `https://interface.music.163.com/api/music/audio/match`.

## ACRCloud

Default credentials are not included. Pass the host, access key, and secret on every call.

```rust
let mut acr = AcrOptions::new("identify-eu-west-1.acrcloud.com", "...", "...");
acr.mode = Some(MatchMode::Humming);
```

## Other

- `include_raw: true` keeps the provider response on `raw`.
- Compressed audio is decoded with rodio (WAV, MP3, FLAC, Ogg, AAC, and others).
- When nothing matches, the library returns `RecognitionError`. `error.backend` is the backend name.

```sh
cargo test --manifest-path rust/liblibrezam/Cargo.toml
```

Shazam fingerprints come from [songrec-lib](https://lib.rs/crates/songrec-lib) 0.5.4 on crates.io. GTK and libadwaita are not used.

## Android NDK

`build-android.sh` cross-compiles `arm64-v8a`, `armeabi-v7a`, `x86_64`, and `x86` with the NDK clang. CMake is required on the host, because the Shazam fingerprint library builds AWS-LC with CMake. API level 26 or newer is required. 64-bit `.so` files are aligned to a 16 KB page boundary. Release `.so` files have debug info stripped.

```sh
export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/android-ndk-r27c"
rust/liblibrezam/build-android.sh
```

To build a single ABI, run `rust/liblibrezam/build-android.sh arm64-v8a`. A debug build uses `ANDROID_BUILD_PROFILE=debug`. If the Rust Android targets are missing, the script runs `rustup target add`.

Outputs:

- `rust/liblibrezam/target/android/jniLibs/<abi>/liblibrezam.so`
- `rust/liblibrezam/target/android/jniLibs/<abi>/liblibrezam.a`
- `rust/liblibrezam/target/android/include/liblibrezam.h`

The shared library exports `liblibrezam_recognize` and `liblibrezam_string_free`. The `c-api` feature enables this C ABI. The input is the audio file bytes, the backend name, and options as JSON. On success, the return value is the recognition result as JSON. The caller frees the string with `liblibrezam_string_free`.

Building a Shazam fingerprint from bytes writes a temporary file. On Android, set `TMPDIR` to the app cache directory before calling.

When linking the static library into your own NDK module, also link `aaudio`, `android`, `log`, `dl`, and `m` in the final link. The shared library is already linked against `libdl`, `libm`, and `libc`.

## License

GNU Affero General Public License v3. Shazam signature generation uses songrec-lib (GPL-3.0-or-later). Distributing them together is under the terms of AGPL-3.0. The Kugou request shape follows lx-music-desktop-enhanced (Apache-2.0).
