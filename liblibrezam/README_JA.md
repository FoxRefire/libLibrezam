# liblibrezam

[English](README.md)

Librezam の各バックエンド（Shazam、AudD、ACRCloud、Tencent、Netease、Kugou）へ音声を送り、同じ形の認識結果を返すライブラリです。

音声はファイルパス、`Blob`、`Uint8Array`（Node.js の `Buffer` を含む）、`ArrayBuffer` のいずれでも渡せます。

```ts
import { recognize } from 'liblibrezam'

const result = await recognize('./clip.wav', 'shazam', {
  shazam: { language: 'ja', country: 'JP' }
})

result.title
result.artist
result.album
result.art
result.spotify
```

`result` は常に `title`、`artist`、`album`、`art`、`backend` を持ちます。API が曲の直リンクを返した項目はそれを使い、空いている配信先には検索 URL を足します。検索 URL が不要なときは `streamingLinks: false` です。

## バックエンド

| 名前 | 別名 | 必要なオプション |
| --- | --- | --- |
| `shazam` | | `shazam.language`、`shazam.country`、`shazam.timezone` |
| `audd` | | `audd.apiToken` |
| `acr` | `acrcloud` | `acr.host`、`acr.accessKey`、`acr.accessSecret`、`acr.mode` |
| `tencent` | `qq`、`qqmusic` | `tencent.mode` |
| `netease` | `ncm` | `netease.proxyUrl`、または Non-Free 版のローカルエンコーダ |
| `kugou` | `kg` | |

`acr.mode` と `tencent.mode` は `original`（元音源）、`humming`（ハミング）、`both` です。省略時は `both` で、元音源の一致を優先します。Tencent では元音源が `fpType=5`、ハミングが `fpType=4` です。`both` は元音源が `not_match` のときだけハミングへ切り替えます。

Shazam の `language` は結果メタデータの言語です。`ja` や `ja-JP` を渡せます。地域を付けて `country` を省略すると、その地域が店頭コードになります。省略時は `en` / `US` です。

## Netease

フィンガープリントの作成には `ncm-recognizer-proxy/ncm-audio-recognize` のプロプライエタリなブロブが必要です。この Free 版にはそのブロブを含めていません。事前処理プロキシの URL を渡してください。

```ts
await recognize(audio, 'netease', {
  netease: { proxyUrl: 'https://example.com/api' }
})
```

プロキシには 48 kHz・モノラル・little-endian の float32 PCM を `application/octet-stream` で送ります。次のいずれかを返します。

- フィンガープリント文字列、または `{ "fingerprint": "..." }`（`rawdata` / `encoded` でも可）
- 既存のフルプロキシと同じ認識結果の配列

フィンガープリントが返った場合、このライブラリが `https://interface.music.163.com/api/music/audio/match` を呼びます。ローカルでフィンガープリントを作る場合は `liblibrezam-nonfree` を使います。

## ACRCloud

デフォルトの認証情報は含めていません。ホスト、アクセスキー、シークレットを毎回指定します。

```ts
await recognize(audio, 'acr', {
  acr: {
    host: 'identify-eu-west-1.acrcloud.com',
    accessKey: '...',
    accessSecret: '...',
    mode: 'humming'
  }
})
```

## その他

- `fetch` で HTTP クライアントを差し替えられます。
- `signal` で中断できます。
- `includeRaw: true` で提供者の応答を `raw` に残します。
- 圧縮音声のデコードは `OfflineAudioContext` で行います。Node.js では `node-web-audio-api` を使います。

一致しない場合は `RecognitionError` を投げます。`error.backend` にバックエンド名が入ります。

リポジトリから使うときは、先にビルドします。

```sh
npm install
npm run build
npm test
```

`shazam-api` は [asivery/node-shazam-api](https://github.com/asivery/node-shazam-api) のコミット `0ad48ce` を GitHub のアーカイブから直接入れます。上流の `files` は `dist` だけですが、その成果物はリポジトリに無いので、`github:` 指定だとソースが落ちます。`npm run build` が依存先の `dist` を生成します。

## ライセンス

GNU Affero General Public License v3 です。Shazam のシグネチャ生成は [asivery/node-shazam-api](https://github.com/asivery/node-shazam-api)（GPL-2.0）を使っています。Kugou のリクエスト形は lx-music-desktop-enhanced（Apache-2.0）に沿っています。
