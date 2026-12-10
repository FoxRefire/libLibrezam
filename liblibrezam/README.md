# liblibrezam

[日本語](README_JA.md)

A library that sends audio to each Librezam backend (Shazam, AudD, ACRCloud, Tencent, Netease, and Kugou) and returns recognition results in the same shape.

Audio can be a file path, a `Blob`, a `Uint8Array` (including a Node.js `Buffer`), or an `ArrayBuffer`.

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

`result` always has `title`, `artist`, `album`, `art`, and `backend`. Fields for which the API returned a direct track link use that link. Empty streaming services are filled in with a search URL. Pass `streamingLinks: false` when search URLs are not wanted.

## Backends

| Name | Aliases | Required options |
| --- | --- | --- |
| `shazam` | | `shazam.language`, `shazam.country`, `shazam.timezone` |
| `audd` | | `audd.apiToken` |
| `acr` | `acrcloud` | `acr.host`, `acr.accessKey`, `acr.accessSecret`, `acr.mode` |
| `tencent` | `qq`, `qqmusic` | `tencent.mode` |
| `netease` | `ncm` | `netease.proxyUrl`, or the local encoder from the non-free package |
| `kugou` | `kg` | |

`acr.mode` and `tencent.mode` are `original` (the source recording), `humming`, and `both`. The default is `both`, which prefers a match against the source recording. On Tencent, the source recording is `fpType=5` and humming is `fpType=4`. With `both`, the library switches to humming only when the source recording returns `not_match`.

Shazam's `language` is the language of the result metadata. `ja` or `ja-JP` can be passed. If a region is included and `country` is omitted, that region becomes the storefront code. The defaults are `en` / `US`.

## Netease

Creating a fingerprint requires the proprietary blob from `ncm-recognizer-proxy/ncm-audio-recognize`. This free package does not include that blob. Pass the URL of a preprocessing proxy.

```ts
await recognize(audio, 'netease', {
  netease: { proxyUrl: 'https://example.com/api' }
})
```

The library sends 48 kHz mono little-endian float32 PCM to the proxy as `application/octet-stream`. The proxy returns one of the following:

- A fingerprint string, or `{ "fingerprint": "..." }` (`rawdata` / `encoded` are also accepted)
- An array of recognition results, in the same shape as an existing full proxy

When a fingerprint is returned, this library calls `https://interface.music.163.com/api/music/audio/match`. To build the fingerprint locally, use `liblibrezam-nonfree`.

## ACRCloud

Default credentials are not included. Pass the host, access key, and secret on every call.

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

## Other

- The HTTP client can be replaced with `fetch`.
- A request can be aborted with `signal`.
- `includeRaw: true` keeps the provider response on `raw`.
- Compressed audio is decoded with `OfflineAudioContext`. On Node.js, `node-web-audio-api` is used.

When nothing matches, the library throws `RecognitionError`. `error.backend` is the backend name.

Build before using the package from this repository.

```sh
npm install
npm run build
npm test
```

`shazam-api` is installed directly from the GitHub archive of [asivery/node-shazam-api](https://github.com/asivery/node-shazam-api) at commit `0ad48ce`. Upstream `files` lists only `dist`, but that build output is not in the repository, so a `github:` specifier would download the source. `npm run build` generates the dependency's `dist`.

## License

GNU Affero General Public License v3. Shazam signature generation uses [asivery/node-shazam-api](https://github.com/asivery/node-shazam-api) (GPL-2.0). The Kugou request shape follows lx-music-desktop-enhanced (Apache-2.0).
