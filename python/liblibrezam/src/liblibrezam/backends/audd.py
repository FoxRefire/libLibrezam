from __future__ import annotations

import httpx

from ..errors import RecognitionError
from ..http import read_json
from ..types import AuddOptions, RecognitionResult


async def recognize_audd(
    data: bytes,
    options: AuddOptions | None,
    include_raw: bool,
    client: httpx.AsyncClient,
) -> RecognitionResult:
    token = (options.api_token if options else "").strip()
    if not token:
        raise RecognitionError("audd", "AudD requires options.audd.api_token")
    endpoint = ((options.endpoint if options and options.endpoint else "") or "").strip() or "https://api.audd.io/"
    services = (
        (options.return_services if options and options.return_services else "") or ""
    ).strip() or "apple_music,spotify,deezer"
    response = await client.post(
        endpoint,
        data={"api_token": token, "return": services},
        files={"file": ("audio", data, "application/octet-stream")},
    )
    payload = read_json(response.status_code, response.content, "audd")
    if not isinstance(payload, dict):
        raise RecognitionError("audd", "AudD recognition found no match")
    if payload.get("status") == "error":
        error = payload.get("error") if isinstance(payload.get("error"), dict) else {}
        raise RecognitionError("audd", error.get("error_message") or "AudD recognition failed")
    result = payload.get("result") if isinstance(payload.get("result"), dict) else None
    if not result or not result.get("title"):
        raise RecognitionError("audd", "AudD recognition found no match")
    song_link = result.get("song_link") if isinstance(result.get("song_link"), str) else ""
    apple = result.get("apple_music") if isinstance(result.get("apple_music"), dict) else {}
    deezer = result.get("deezer") if isinstance(result.get("deezer"), dict) else {}
    spotify = result.get("spotify") if isinstance(result.get("spotify"), dict) else {}
    external = spotify.get("external_urls") if isinstance(spotify.get("external_urls"), dict) else {}
    return RecognitionResult(
        title=str(result["title"]),
        artist=str(result.get("artist") or ""),
        album=str(result.get("album") or ""),
        art=f"{song_link}?thumb" if song_link else "",
        raw=payload if include_raw else None,
        apple=apple.get("url") if isinstance(apple.get("url"), str) else None,
        deezer=deezer.get("link") if isinstance(deezer.get("link"), str) else None,
        spotify=external.get("spotify") if isinstance(external.get("spotify"), str) else None,
    )
