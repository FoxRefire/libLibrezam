# liblibrezam-nonfree

[日本語](README_JA.md)

The same `recognize(audio, backend, options)` as `liblibrezam`. For Netease only, fingerprints are created locally with the bundled proprietary blob. There is no need to pass a proxy URL to the free package.

```ts
import { recognize, createNeteaseFingerprint } from 'liblibrezam-nonfree'

const result = await recognize('./clip.wav', 'netease', {
  netease: { duration: 6 }
})
```

`vendor/sandbox.bundle.cjs` and `vendor/afp.wasm` are the blobs from `ncm-recognizer-proxy/ncm-audio-recognize`. They are not included in the free package. See `NOTICE` for details.

Track lookup after local fingerprinting still goes to `https://interface.music.163.com/api/music/audio/match`. Passing `netease.proxyUrl` has no effect on Netease recognition in this package.

Shazam language, AudD / ACRCloud API credentials, and the Tencent and ACRCloud modes `original` / `humming` / `both` use the same options as the free package. Default ACRCloud credentials are not included here either.

Audio input is a file path, a `Blob`, a `Uint8Array`, or an `ArrayBuffer`. Node.js only.

```sh
npm install
npm test
```

`npm test` also builds the neighboring `liblibrezam`.
