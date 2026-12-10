from __future__ import annotations

import json
import uuid
from typing import Any
from urllib.parse import urlsplit

import httpx

from ..audio import decode_mono, float32_le
from ..errors import RecognitionError
from ..http import read_json
from ..types import NeteaseOptions, RecognitionResult, RecognizeOptions

MATCH_URL = "https://interface.music.163.com/api/music/audio/match"


def assert_netease_options(options: RecognizeOptions) -> None:
    netease = options.netease
    proxy_url = (netease.proxy_url if netease else "").strip()
    if not proxy_url:
        raise RecognitionError(
            "netease",
            "Netease fingerprinting requires options.netease.proxy_url. This build does not include a fingerprint blob.",
        )
    parsed = urlsplit(proxy_url)
    scheme = parsed.scheme.lower()
    if scheme not in {"http", "https"} or not parsed.netloc:
        if scheme and scheme not in {"http", "https"}:
            raise RecognitionError("netease", "options.netease.proxy_url must be an http(s) URL")
        raise RecognitionError("netease", "options.netease.proxy_url must be an absolute URL")


def fingerprint_from_proxy(payload: Any) -> str | None:
    if isinstance(payload, str) and payload.strip():
        return payload.strip()
    if not isinstance(payload, dict):
        return None
    for key in ("fingerprint", "rawdata", "encoded"):
        value = payload.get(key)
        if isinstance(value, str) and value.strip():
            return value.strip()
    return None


def result_from_proxy(payload: Any) -> Any:
    if isinstance(payload, list):
        return payload
    if not isinstance(payload, dict):
        return None
    data = payload.get("data")
    if isinstance(data, dict) and "result" in data:
        return data.get("result")
    if isinstance(payload.get("result"), list):
        return payload["result"]
    return None


def map_song(result: Any, raw: Any, include_raw: bool) -> RecognitionResult:
    songs = result if isinstance(result, list) else []
    first = songs[0] if songs and isinstance(songs[0], dict) else None
    song = first.get("song") if isinstance(first, dict) and isinstance(first.get("song"), dict) else None
    if not song or not song.get("name"):
        raise RecognitionError("netease", "Netease recognition found no match")
    artists = song.get("artists") if isinstance(song.get("artists"), list) else []
    artist = ""
    if artists and isinstance(artists[0], dict):
        artist = str(artists[0].get("name") or "")
    album = song.get("album") if isinstance(song.get("album"), dict) else {}
    return RecognitionResult(
        title=str(song["name"]),
        artist=artist,
        album=str(album.get("name") or ""),
        art=str(album.get("picUrl") or ""),
        raw=raw if include_raw else None,
    )


async def _match_fingerprint(
    fingerprint: str,
    netease: NeteaseOptions,
    client: httpx.AsyncClient,
) -> Any:
    response = await client.post(
        MATCH_URL,
        data={
            "sessionId": netease.session_id or str(uuid.uuid4()),
            "algorithmCode": netease.algorithm_code or "shazam_v2",
            "duration": str(netease.duration if netease.duration is not None else 6),
            "rawdata": fingerprint,
            "times": str(netease.times if netease.times is not None else 2),
            "decrypt": netease.decrypt or "1",
        },
        headers={
            "accept": "*/*",
            "accept-language": "en-US,en;q=0.9,zh-CN;q=0.8,zh;q=0.7",
            "content-type": "application/x-www-form-urlencoded; charset=UTF-8",
            "origin": "chrome-extension://pgphbbekcgpfaekhcbjamjjkegcclhhd",
            "user-agent": (
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) "
                "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/102.0.0.0 Safari/537.36"
            ),
        },
    )
    payload = read_json(response.status_code, response.content, "netease")
    if not isinstance(payload, dict):
        return None
    data = payload.get("data")
    if isinstance(data, dict):
        return data.get("result")
    return None


async def recognize_netease(
    data: bytes,
    options: RecognizeOptions,
    client: httpx.AsyncClient,
) -> RecognitionResult:
    assert_netease_options(options)
    netease = options.netease
    assert netease is not None
    samples = decode_mono(data, 48000, "netease")
    response = await client.post(
        netease.proxy_url.strip(),
        content=float32_le(samples),
        headers={"content-type": "application/octet-stream"},
    )
    if response.status_code < 200 or response.status_code >= 300:
        raise RecognitionError("netease", f"Netease proxy failed ({response.status_code})")
    text = response.content.decode("utf-8", errors="replace").strip()
    if not text:
        raise RecognitionError("netease", "Netease proxy returned an empty body")
    payload: Any = text
    if text.startswith(("{", "[", '"')):
        try:
            payload = json.loads(text)
        except json.JSONDecodeError as error:
            raise RecognitionError("netease", "Netease proxy returned invalid JSON") from error
    fingerprint = fingerprint_from_proxy(payload)
    if fingerprint and not isinstance(payload, list):
        result = await _match_fingerprint(fingerprint, netease, client)
        return map_song(result, result, options.include_raw)
    result = result_from_proxy(payload)
    if result is not None:
        return map_song(result, payload, options.include_raw)
    raise RecognitionError("netease", "Netease proxy response was not a fingerprint or a recognition result")
