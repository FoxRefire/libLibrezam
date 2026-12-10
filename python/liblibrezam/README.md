# liblibrezam

Librezam の各バックエンド（Shazam、AudD、ACRCloud、Tencent、Netease、Kugou）へ音声を送り、同じ形の認識結果を返す Python ライブラリです。TypeScript 版と同じフィールドを返します。

Shazam の指紋生成と問い合わせは [ShazamIO](https://github.com/shazamio/ShazamIO) が行います。同梱の `python/ShazamIO` を使います。

音声はファイルパスか、ファイルそのもののバイト列です。

```python
import asyncio
from liblibrezam import RecognizeOptions, ShazamOptions, recognize

async def main():
    result = await recognize("./clip.wav", "shazam", RecognizeOptions(
        shazam=ShazamOptions(language="ja", country="JP")
    ))
    print(result.title, result.artist, result.album, result.spotify)

asyncio.run(main())
```

`result` は常に `title`、`artist`、`album`、`art`、`backend` を持ちます。API が曲の直リンクを返した項目はそれを使い、空いている配信先には検索 URL を足します。検索 URL が不要なときは `streaming_links=False` です。

## バックエンド

| 名前 | 別名 | 必要なオプション |
| --- | --- | --- |
| `shazam` | | `shazam.language`、`shazam.country`、`shazam.timezone` |
| `audd` | | `audd.api_token` |
| `acr` | `acrcloud` | `acr.host`、`acr.access_key`、`acr.access_secret`、`acr.mode` |
| `tencent` | `qq`、`qqmusic` | `tencent.mode` |
| `netease` | `ncm` | `netease.proxy_url` |
| `kugou` | `kg` | |

`acr.mode` と `tencent.mode` は `original`（元音源）、`humming`（ハミング）、`both` です。省略時は `both` で、元音源の一致を優先します。Tencent では元音源が `fpType=5`、ハミングが `fpType=4` です。`both` は元音源が `not_match` のときだけハミングへ切り替えます。

Shazam の `language` は結果メタデータの言語です。`ja` や `ja-JP` を渡せます。地域を付けて `country` を省略すると、その地域が店頭コードになります。省略時は `en` / `US` です。指紋は ShazamIO が作り、`timezone` は ShazamIO のリクエスト形に載せて送ります。省略時は `Europe/Paris` です。

Shazam 以外の HTTP は `RecognizeOptions.client` に渡した `httpx.AsyncClient` を使います。Shazam は ShazamIO 自身のクライアントを使います。

## Netease

フィンガープリントの作成にはプロプライエタリなブロブが必要です。このパッケージにはブロブもローカルエンコーダも含めていません。事前処理プロキシの URL だけを渡します。

```python
await recognize(audio, "netease", RecognizeOptions(
    netease=NeteaseOptions(proxy_url="https://example.com/api")
))
```

プロキシには 48 kHz・モノラル・little-endian の float32 PCM を `application/octet-stream` で送ります。次のいずれかを返します。

- フィンガープリント文字列、または `{ "fingerprint": "..." }`（`rawdata` / `encoded` でも可）
- 既存のフルプロキシと同じ認識結果の配列

フィンガープリントが返った場合、このライブラリが `https://interface.music.163.com/api/music/audio/match` を呼びます。

## ACRCloud

デフォルトの認証情報は含めていません。ホスト、アクセスキー、シークレットを毎回指定します。

```python
await recognize(audio, "acr", RecognizeOptions(
    acr=AcrOptions(
        host="identify-eu-west-1.acrcloud.com",
        access_key="...",
        access_secret="...",
        mode="humming",
    )
))
```

## その他

- `include_raw=True` で提供者の応答を `raw` に残します。
- WAV（PCM 16bit / 8bit、IEEE float 32bit）はそのままデコードします。それ以外は `ffmpeg` が必要です。
- 一致しない場合は `RecognitionError` を投げます。`error.backend` にバックエンド名が入ります。

```sh
pip install -e python/liblibrezam
python -m unittest discover -s python/liblibrezam/tests
```

`pip install` は隣の `python/ShazamIO` も入れます。

## ライセンス

GNU Affero General Public License v3 です。Shazam は ShazamIO（MIT）を使います。Kugou のリクエスト形は lx-music-desktop-enhanced（Apache-2.0）に沿っています。
