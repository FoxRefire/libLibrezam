# libLibrezam

[English](README.md)

Librezam の各バックエンド（Shazam、AudD、ACRCloud、Tencent、Netease、Kugou）へ音声を送り、同じ形の認識結果を返すライブラリです。

各パッケージは `recognize(audio, backend, options)` を出します。結果は常に `title`、`artist`、`album`、`art`、`backend` を持ちます。API が曲の直リンクを返した項目はそれを使い、空いている配信先には検索 URL を足します。

## パッケージ

| パッケージ | パス | メモ |
| --- | --- | --- |
| TypeScript | [`liblibrezam`](liblibrezam/README_JA.md) | Node.js 20 以上。Free 版。Netease のフィンガープリントは事前処理プロキシ経由です。 |
| TypeScript（Non-Free） | [`liblibrezam-nonfree`](liblibrezam-nonfree/README_JA.md) | 同じ API。Netease のフィンガープリントは同梱のプロプライエタリなブロブでローカルに作ります。Node.js 専用です。 |
| Python | [`python/liblibrezam`](python/liblibrezam/README_JA.md) | Python 3.11 以上。Shazam は [shazamio](https://pypi.org/project/shazamio/) を使います。 |
| Rust | [`rust/liblibrezam`](rust/liblibrezam/README_JA.md) | Rust 1.92 以上。Android NDK ビルドと C ABI を含みます。Shazam は [songrec-lib](https://lib.rs/crates/songrec-lib) を使います。 |

使い方、バックエンドのオプション、ビルド手順は各パッケージの README にあります。

## バックエンド

| 名前 | 別名 | 認証情報 |
| --- | --- | --- |
| `shazam` | | 不要。`language`、`country`、`timezone` で結果メタデータと店頭を選びます。 |
| `audd` | | API トークン |
| `acr` | `acrcloud` | ホスト、アクセスキー、シークレット。デフォルトの認証情報は含めていません。 |
| `tencent` | `qq`、`qqmusic` | 不要。`mode` は `original`、`humming`、`both` です。 |
| `netease` | `ncm` | Free 版は事前処理プロキシ。`liblibrezam-nonfree` はローカルエンコーダです。 |
| `kugou` | `kg` | 不要。 |

`acr` と `tencent` は `original`（元音源）、`humming`（ハミング）、`both` を受けます。省略時は `both` で、元音源の一致を優先し、元音源が `not_match` のときだけハミングへ切り替えます。

## ライセンス

TypeScript の Free 版は GNU Affero General Public License v3 です。Python 版と Rust 版は GNU General Public License v3 です。各パッケージの `LICENSE` を見てください。

`liblibrezam-nonfree` は同じ AGPL-3.0 のソースと、プロプライエタリな Netease のフィンガープリント用ブロブを同梱します。そのブロブはフリーソフトウェアではありません。[`liblibrezam-nonfree/NOTICE`](liblibrezam-nonfree/NOTICE) を見てください。
