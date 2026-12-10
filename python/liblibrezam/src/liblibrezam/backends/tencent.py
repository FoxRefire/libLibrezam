from __future__ import annotations

import base64
import time
from typing import Any

import httpx

from ..audio import decode_mono, float_to_s16le
from ..errors import RecognitionError
from ..http import read_json
from ..modes import resolve_mode
from ..types import RecognitionResult, TencentOptions

DEFAULT_ENDPOINT = "https://c6.y.qq.com/youtu/humming/search"


def decode_text(value: str | None) -> str:
    if not value:
        return ""
    try:
        return base64.b64decode(value, validate=True).decode("utf-8")
    except (ValueError, UnicodeDecodeError):
        return value


def _matched(response: dict[str, Any]) -> bool:
    songs = response.get("songlist")
    if not isinstance(songs, list) or not songs or not isinstance(songs[0], dict):
        return False
    return bool(songs[0].get("songname"))


async def _make_request(
    pcm: bytes,
    session_id: int,
    fp_type: int,
    endpoint: str,
    client: httpx.AsyncClient,
) -> dict[str, Any]:
    response = await client.post(
        endpoint,
        params={"sessionid": str(session_id), "recognizetype": "1", "fpType": str(fp_type)},
        content=base64.b64encode(pcm).decode("ascii"),
        headers={"content-type": "text/plain;charset=UTF-8"},
    )
    payload = read_json(response.status_code, response.content, "tencent")
    if not isinstance(payload, dict):
        raise RecognitionError("tencent", "Tencent recognition found no match")
    return payload


async def recognize_tencent(
    data: bytes,
    options: TencentOptions | None,
    include_raw: bool,
    client: httpx.AsyncClient,
) -> RecognitionResult:
    mode = resolve_mode(options.mode if options else None, "tencent")
    endpoint = ((options.endpoint if options and options.endpoint else "") or "").strip() or DEFAULT_ENDPOINT
    pcm = float_to_s16le(decode_mono(data, 8000, "tencent"))
    session_id = time.time_ns() // 1_000_000
    if mode == "humming":
        response = await _make_request(pcm, session_id, 4, endpoint, client)
    elif mode == "original":
        response = await _make_request(pcm, session_id, 5, endpoint, client)
    else:
        response = await _make_request(pcm, session_id, 5, endpoint, client)
        if response.get("message") == "not_match":
            response = await _make_request(pcm, session_id, 4, endpoint, client)
    songs = response.get("songlist") if isinstance(response.get("songlist"), list) else []
    song = songs[0] if songs and isinstance(songs[0], dict) else None
    if not _matched(response) or song is None:
        raise RecognitionError("tencent", "Tencent recognition found no match")
    album_mid = song.get("albummid")
    return RecognitionResult(
        title=decode_text(song.get("songname") if isinstance(song.get("songname"), str) else None),
        artist=decode_text(song.get("singername") if isinstance(song.get("singername"), str) else None),
        album=decode_text(song.get("albumname") if isinstance(song.get("albumname"), str) else None),
        art=f"https://y.gtimg.cn/music/photo_new/T002R300x300M000{album_mid}.jpg" if album_mid else "",
        raw=response if include_raw else None,
    )
