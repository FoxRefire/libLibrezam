from __future__ import annotations

import base64
import hashlib
import hmac
import time

import httpx

from ..errors import RecognitionError
from ..http import read_json
from ..modes import resolve_mode
from ..types import AcrOptions, MatchMode, RecognitionResult


def identify_url(host: str) -> str:
    trimmed = host.strip().rstrip("/")
    if trimmed.lower().startswith(("http://", "https://")):
        return f"{trimmed}/v1/identify"
    return f"https://{trimmed}/v1/identify"


def js_timestamp(millis: int | None = None) -> str:
    """`Date.now() / 1000` rendered the way JavaScript stringifies a number."""
    value = time.time_ns() // 1_000_000 if millis is None else millis
    seconds, fraction = divmod(value, 1000)
    if fraction == 0:
        return str(seconds)
    return f"{seconds}.{fraction:03d}".rstrip("0")


def acr_signature(access_key: str, access_secret: str, timestamp: str) -> str:
    payload = "\n".join(["POST", "/v1/identify", access_key, "audio", "1", timestamp])
    digest = hmac.new(access_secret.encode(), payload.encode(), hashlib.sha1).digest()
    return base64.b64encode(digest).decode()


def _nested(value: object, *keys: str) -> object:
    current = value
    for key in keys:
        if not isinstance(current, dict):
            return None
        current = current.get(key)
    return current


def _metadata(payload: dict[str, object], mode: MatchMode) -> dict[str, object] | None:
    metadata = payload.get("metadata") if isinstance(payload.get("metadata"), dict) else {}
    music = metadata.get("music") if isinstance(metadata.get("music"), list) else []
    humming = metadata.get("humming") if isinstance(metadata.get("humming"), list) else []
    music_item = music[0] if music and isinstance(music[0], dict) else None
    humming_item = humming[0] if humming and isinstance(humming[0], dict) else None
    if mode == "original":
        return music_item
    if mode == "humming":
        return humming_item
    return music_item or humming_item


async def recognize_acr(
    data: bytes,
    options: AcrOptions | None,
    include_raw: bool,
    client: httpx.AsyncClient,
) -> RecognitionResult:
    host = (options.host if options else "").strip()
    access_key = (options.access_key if options else "").strip()
    access_secret = (options.access_secret if options else "").strip()
    if not host or not access_key or not access_secret:
        raise RecognitionError(
            "acr",
            "ACRCloud requires options.acr.host, options.acr.access_key, and options.acr.access_secret. This library does not include default ACR credentials.",
        )
    mode = resolve_mode(options.mode if options else None, "acr")
    timestamp = js_timestamp()
    response = await client.post(
        identify_url(host),
        data={
            "access_key": access_key,
            "data_type": "audio",
            "signature_version": "1",
            "signature": acr_signature(access_key, access_secret, timestamp),
            "timestamp": timestamp,
            "sample_bytes": str(len(data)),
        },
        files={"sample": ("sample", data, "application/octet-stream")},
    )
    payload = read_json(response.status_code, response.content, "acr")
    if not isinstance(payload, dict):
        raise RecognitionError("acr", "ACRCloud recognition found no match")
    metadata = _metadata(payload, mode)
    title = metadata.get("title") if metadata else None
    if not isinstance(title, str) or not title:
        status = payload.get("status") if isinstance(payload.get("status"), dict) else {}
        raise RecognitionError("acr", status.get("msg") or "ACRCloud recognition found no match")
    assert metadata is not None
    artists = metadata.get("artists") if isinstance(metadata.get("artists"), list) else []
    artist = ""
    if artists and isinstance(artists[0], dict):
        artist = str(artists[0].get("name") or "")
    album = metadata.get("album") if isinstance(metadata.get("album"), dict) else {}
    deezer_id = _nested(metadata, "external_metadata", "deezer", "track", "id")
    spotify_id = _nested(metadata, "external_metadata", "spotify", "track", "id")
    youtube_id = _nested(metadata, "external_metadata", "youtube", "vid")
    return RecognitionResult(
        title=title,
        artist=artist,
        album=str(album.get("name") or ""),
        art="",
        raw=payload if include_raw else None,
        deezer=f"https://www.deezer.com/track/{deezer_id}" if deezer_id else None,
        spotify=f"https://open.spotify.com/track/{spotify_id}" if spotify_id else None,
        youtube=f"https://www.youtube.com/watch?v={youtube_id}" if youtube_id else None,
    )
