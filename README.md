# libLibrezam

[日本語](README_JA.md)

Libraries that send audio to the Librezam backends (Shazam, AudD, ACRCloud, Tencent, Netease, and Kugou) and return recognition results in the same shape.

Each package exposes `recognize(audio, backend, options)`. A result always has `title`, `artist`, `album`, `art`, and `backend`. When an API returns a direct track link, that link is used. Empty streaming services are filled in with a search URL.

## Packages

| Package | Path | Notes |
| --- | --- | --- |
| TypeScript | [`liblibrezam`](liblibrezam/README.md) | Node.js 20+. Free build. Netease fingerprinting goes through a preprocessing proxy. |
| TypeScript, non-free | [`liblibrezam-nonfree`](liblibrezam-nonfree/README.md) | Same API. Netease fingerprints are built locally with the bundled proprietary blob. Node.js only. |
| Python | [`python/liblibrezam`](python/liblibrezam/README.md) | Python 3.11+. Shazam uses [shazamio](https://pypi.org/project/shazamio/). |
| Rust | [`rust/liblibrezam`](rust/liblibrezam/README.md) | Rust 1.92+. Includes an Android NDK build and a C ABI. Shazam uses [songrec-lib](https://lib.rs/crates/songrec-lib). |

Usage, backend options, and build steps are in each package README.

## Backends

| Name | Aliases | Credentials |
| --- | --- | --- |
| `shazam` | | None. `language`, `country`, and `timezone` select the result metadata and storefront. |
| `audd` | | API token |
| `acr` | `acrcloud` | Host, access key, and access secret. No default credentials are shipped. |
| `tencent` | `qq`, `qqmusic` | None. `mode` is `original`, `humming`, or `both`. |
| `netease` | `ncm` | A preprocessing proxy in the free packages, or the local encoder in `liblibrezam-nonfree`. |
| `kugou` | `kg` | None. |

`acr` and `tencent` accept `original` (the source recording), `humming`, and `both`. The default is `both`, which prefers the source recording and switches to humming only when that attempt returns `not_match`.

## License

The TypeScript free package is GNU Affero General Public License v3. The Python and Rust packages are GNU General Public License v3. See each package `LICENSE`.

`liblibrezam-nonfree` ships the same AGPL-3.0 sources together with a proprietary Netease fingerprint blob. That blob is not Free Software. See [`liblibrezam-nonfree/NOTICE`](liblibrezam-nonfree/NOTICE).
