# liblibrezam-nonfree

[English](README.md)

`liblibrezam` と同じ `recognize(audio, backend, options)` です。Netease だけ、同梱したプロプライエタリなブロブでフィンガープリントをローカルに作ります。Free 版へプロキシ URL を渡す必要はありません。

```ts
import { recognize, createNeteaseFingerprint } from 'liblibrezam-nonfree'

const result = await recognize('./clip.wav', 'netease', {
  netease: { duration: 6 }
})
```

`vendor/sandbox.bundle.cjs` と `vendor/afp.wasm` は `ncm-recognizer-proxy/ncm-audio-recognize` にあるブロブです。Free 版には入れていません。詳しくは `NOTICE` を見てください。

ローカル作成後の曲検索は、これまでどおり `https://interface.music.163.com/api/music/audio/match` です。`netease.proxyUrl` を渡しても、このパッケージの Netease 認識では使いません。

Shazam の言語、AudD / ACRCloud の API 情報、Tencent と ACRCloud の `original` / `humming` / `both` は Free 版と同じオプションです。ACRCloud のデフォルト認証情報はこちらにもありません。

音声の入力はファイルパス、`Blob`、`Uint8Array`、`ArrayBuffer` です。Node.js 専用です。

```sh
npm install
npm test
```

`npm test` は隣の `liblibrezam` もビルドします。
