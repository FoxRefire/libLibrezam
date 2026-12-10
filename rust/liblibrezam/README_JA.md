# liblibrezam

[English](README.md)

Librezam の各バックエンド（Shazam、AudD、ACRCloud、Tencent、Netease、Kugou）へ音声を送り、同じ形の認識結果を返す Rust ライブラリです。TypeScript 版と同じフィールドを返します。

Shazam の指紋は [songrec-lib](https://lib.rs/crates/songrec-lib) が作ります。言語・国・タイムゾーンを指定できるよう、Shazam への HTTP リクエスト自体はこのクレートが送ります。

音声はファイルパスか、ファイルそのもののバイト列です。`recognize` は非同期で、実行には tokio のランタイムが必要です。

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

`result` は常に `title`、`artist`、`album`、`art`、`backend` を持ちます。API が曲の直リンクを返した項目はそれを使い、空いている配信先には検索 URL を足します。検索 URL が不要なときは `streaming_links: false` です。

## バックエンド

| 名前 | 別名 | 必要なオプション |
| --- | --- | --- |
| `shazam` | | `shazam.language`、`shazam.country`、`shazam.timezone` |
| `audd` | | `audd.api_token` |
| `acr` | `acrcloud` | `acr.host`、`acr.access_key`、`acr.access_secret`、`acr.mode` |
| `tencent` | `qq`、`qqmusic` | `tencent.mode` |
| `netease` | `ncm` | `netease.proxy_url` |
| `kugou` | `kg` | |

`MatchMode` は `Original`（元音源）、`Humming`（ハミング）、`Both` です。省略時は `Both` で、元音源の一致を優先します。Tencent では元音源が `fpType=5`、ハミングが `fpType=4` です。`Both` は元音源が `not_match` のときだけハミングへ切り替えます。

Shazam の `language` は結果メタデータの言語です。`ja` や `ja-JP` を渡せます。地域を付けて `country` を省略すると、その地域が店頭コードになります。省略時は `en` / `US` です。`timezone` の省略時は `Europe/Paris` です。

`RecognizeOptions.http` で HTTP クライアントを差し替えられます。既定は rustls を使う reqwest です。

## Netease

フィンガープリントの作成にはプロプライエタリなブロブが必要です。このクレートにはブロブもローカルエンコーダも含めていません。事前処理プロキシの URL だけを渡します。

```rust
options.netease = Some(NeteaseOptions::new("https://example.com/api"));
recognize(audio, "netease", &options).await?;
```

プロキシには 48 kHz・モノラル・little-endian の float32 PCM を `application/octet-stream` で送ります。次のいずれかを返します。

- フィンガープリント文字列、または `{ "fingerprint": "..." }`（`rawdata` / `encoded` でも可）
- 既存のフルプロキシと同じ認識結果の配列

フィンガープリントが返った場合、このライブラリが `https://interface.music.163.com/api/music/audio/match` を呼びます。

## ACRCloud

デフォルトの認証情報は含めていません。ホスト、アクセスキー、シークレットを毎回指定します。

```rust
let mut acr = AcrOptions::new("identify-eu-west-1.acrcloud.com", "...", "...");
acr.mode = Some(MatchMode::Humming);
```

## その他

- `include_raw: true` で提供者の応答を `raw` に残します。
- 圧縮音声のデコードは rodio（WAV、MP3、FLAC、Ogg、AAC など）です。
- 一致しない場合は `RecognitionError` を返します。`error.backend` にバックエンド名が入ります。

```sh
cargo test --manifest-path rust/liblibrezam/Cargo.toml
```

Shazam の指紋は crates.io の [songrec-lib](https://lib.rs/crates/songrec-lib) 0.5.4 です。GTK や libadwaita は使いません。

## Android NDK

`build-android.sh` は NDK の clang で `arm64-v8a`、`armeabi-v7a`、`x86_64`、`x86` をクロスコンパイルします。ホストに CMake が必要です。Shazam の指紋ライブラリが AWS-LC を CMake で組み立てるためです。API 26 以上が必要です。64-bit の `.so` は 16 KB ページ境界に揃えます。リリースビルドの `.so` はデバッグ情報を削ります。

```sh
export ANDROID_NDK_HOME="$HOME/Android/Sdk/ndk/android-ndk-r27c"
rust/liblibrezam/build-android.sh
```

特定の ABI だけ作るときは `rust/liblibrezam/build-android.sh arm64-v8a` です。デバッグビルドは `ANDROID_BUILD_PROFILE=debug` です。Rust の Android ターゲットが無ければ、スクリプトが `rustup target add` します。

成果物は次の場所です。

- `rust/liblibrezam/target/android/jniLibs/<abi>/liblibrezam.so`
- `rust/liblibrezam/target/android/jniLibs/<abi>/liblibrezam.a`
- `rust/liblibrezam/target/android/include/liblibrezam.h`

共有ライブラリは `liblibrezam_recognize` と `liblibrezam_string_free` を出します。`c-api` feature がこの C ABI を有効にします。入力は音声ファイルのバイト列、バックエンド名、オプションの JSON です。成功時の戻り値は認識結果の JSON です。呼び出し側は `liblibrezam_string_free` で文字列を解放します。

バイト列から Shazam の指紋を作るときは一時ファイルを書きます。Android では呼ぶ前に `TMPDIR` をアプリのキャッシュディレクトリにしてください。

静的ライブラリを自分の NDK モジュールにリンクするときは、最終リンクで `aaudio`、`android`、`log`、`dl`、`m` も付けます。共有ライブラリは `libdl`、`libm`、`libc` にリンク済みです。

## ライセンス

GNU Affero General Public License v3 です。Shazam のシグネチャ生成は songrec-lib（GPL-3.0-or-later）を使います。組み合わせて配るときの条件は AGPL-3.0 になります。Kugou のリクエスト形は lx-music-desktop-enhanced（Apache-2.0）に沿っています。
