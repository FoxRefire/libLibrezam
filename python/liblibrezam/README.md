# liblibrezam

[日本語](README_JA.md)

A Python library that sends audio to each Librezam backend (Shazam, AudD, ACRCloud, Tencent, Netease, and Kugou) and returns recognition results in the same shape. It returns the same fields as the TypeScript package.

Shazam fingerprint generation and queries are handled by [shazamio](https://pypi.org/project/shazamio/) on PyPI.

Audio is a file path or the raw bytes of the file.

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

`result` always has `title`, `artist`, `album`, `art`, and `backend`. Fields for which the API returned a direct track link use that link. Empty streaming services are filled in with a search URL. Pass `streaming_links=False` when search URLs are not wanted.

## Backends

| Name | Aliases | Required options |
| --- | --- | --- |
| `shazam` | | `shazam.language`, `shazam.country`, `shazam.timezone` |
| `audd` | | `audd.api_token` |
| `acr` | `acrcloud` | `acr.host`, `acr.access_key`, `acr.access_secret`, `acr.mode` |
| `tencent` | `qq`, `qqmusic` | `tencent.mode` |
| `netease` | `ncm` | `netease.proxy_url` |
| `kugou` | `kg` | |

`acr.mode` and `tencent.mode` are `original` (the source recording), `humming`, and `both`. The default is `both`, which prefers a match against the source recording. On Tencent, the source recording is `fpType=5` and humming is `fpType=4`. With `both`, the library switches to humming only when the source recording returns `not_match`.

Shazam's `language` is the language of the result metadata. `ja` or `ja-JP` can be passed. If a region is included and `country` is omitted, that region becomes the storefront code. The defaults are `en` / `US`. Fingerprints are built by shazamio, and `timezone` is sent in the request shape shazamio uses. The default timezone is `Europe/Paris`.

HTTP for backends other than Shazam uses the `httpx.AsyncClient` passed as `RecognizeOptions.client`. Shazam uses shazamio's own client.

## Netease

Creating a fingerprint requires a proprietary blob. This package includes neither the blob nor a local encoder. Pass only the URL of a preprocessing proxy.

```python
await recognize(audio, "netease", RecognizeOptions(
    netease=NeteaseOptions(proxy_url="https://example.com/api")
))
```

The library sends 48 kHz mono little-endian float32 PCM to the proxy as `application/octet-stream`. The proxy returns one of the following:

- A fingerprint string, or `{ "fingerprint": "..." }` (`rawdata` / `encoded` are also accepted)
- An array of recognition results, in the same shape as an existing full proxy

When a fingerprint is returned, this library calls `https://interface.music.163.com/api/music/audio/match`.

## ACRCloud

Default credentials are not included. Pass the host, access key, and secret on every call.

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

## Other

- `include_raw=True` keeps the provider response on `raw`.
- WAV (PCM 16-bit / 8-bit and IEEE float 32-bit) is decoded as-is. Other formats require `ffmpeg`.
- When nothing matches, the library raises `RecognitionError`. `error.backend` is the backend name.

```sh
pip install -e python/liblibrezam
python -m unittest discover -s python/liblibrezam/tests
```

`shazamio` is installed as a PyPI dependency.

## License

GNU Affero General Public License v3. Shazam uses shazamio (MIT). The Kugou request shape follows lx-music-desktop-enhanced (Apache-2.0).
