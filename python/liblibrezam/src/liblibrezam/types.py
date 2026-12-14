from __future__ import annotations

import os
from dataclasses import dataclass
from typing import Any, Literal

import httpx

BACKENDS = ("shazam", "audd", "acr", "tencent", "netease", "kugou")

BackendName = Literal["shazam", "audd", "acr", "tencent", "netease", "kugou"]
MatchMode = Literal["original", "humming", "both"]
AudioInput = str | os.PathLike[str] | bytes | bytearray | memoryview


@dataclass
class ShazamOptions:
    """Language of the returned metadata. `ja` and `ja-JP` are both accepted.

    A region inside `language` is used as the storefront when `country` is omitted.
    Defaults are `en` and `US`. `timezone` is placed in the discovery request.
    The default is `Europe/Paris`.
    """

    language: str | None = None
    country: str | None = None
    timezone: str | None = None


@dataclass
class AuddOptions:
    """AudD token. This library does not supply one."""

    api_token: str
    endpoint: str | None = None
    #: Comma-separated extra services. Sent as AudD's `return` field.
    return_services: str | None = None


@dataclass
class AcrOptions:
    """ACRCloud identify host, access key, and secret. No default credentials are built in."""

    host: str
    access_key: str
    access_secret: str
    mode: MatchMode | None = None


@dataclass
class TencentOptions:
    """`original` uses fpType 5, `humming` uses fpType 4, and `both` tries humming after `not_match`."""

    mode: MatchMode | None = None
    endpoint: str | None = None


@dataclass
class NeteaseOptions:
    """Preprocessing proxy. The free build has no local fingerprint encoder and no proprietary blob.

    The proxy receives little-endian float32 mono PCM at 48 kHz and returns a fingerprint
    or a finished recognition payload.
    """

    proxy_url: str
    duration: int | None = None
    session_id: str | None = None
    algorithm_code: str | None = None
    times: int | None = None
    decrypt: str | None = None


@dataclass
class KugouOptions:
    endpoint: str | None = None
    app_id: int | None = None
    client_version: int | None = None


@dataclass
class RecognizeOptions:
    streaming_links: bool = True
    include_raw: bool = False
    #: HTTP client for every backend except Shazam, which uses shazamio's client.
    client: httpx.AsyncClient | None = None
    shazam: ShazamOptions | None = None
    audd: AuddOptions | None = None
    acr: AcrOptions | None = None
    tencent: TencentOptions | None = None
    netease: NeteaseOptions | None = None
    kugou: KugouOptions | None = None


@dataclass
class RecognitionResult:
    title: str
    artist: str
    album: str
    art: str
    backend: str = ""
    raw: Any = None
    apple: str | None = None
    deezer: str | None = None
    spotify: str | None = None
    youtube: str | None = None
    youtube_music: str | None = None
    kkbox: str | None = None
    soundcloud: str | None = None
    tidal: str | None = None
    beatport: str | None = None
    qq_music: str | None = None
    netease_music: str | None = None
    google_search: str | None = None
    duckduckgo_search: str | None = None
    musicbrainz: str | None = None
    lrclib: str | None = None
