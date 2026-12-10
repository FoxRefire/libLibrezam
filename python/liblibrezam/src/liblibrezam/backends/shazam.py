from __future__ import annotations

import re
from typing import Any

from ..errors import RecognitionError
from ..types import RecognitionResult, ShazamOptions

_LANGUAGE = re.compile(r"^[a-z]{2,8}$", re.IGNORECASE)
_COUNTRY = re.compile(r"^[a-z]{2}$", re.IGNORECASE)


def resolve_shazam_locale(options: ShazamOptions | None) -> tuple[str, str]:
    language = (options.language if options and options.language else "").strip() or "en"
    country = (options.country if options and options.country else "").strip()
    parts = re.split(r"[-_]", language)
    if len(parts) > 1:
        language = parts[0]
        if not country and len(parts) > 1 and parts[1]:
            country = parts[1]
    supplied_language = options.language if options else None
    if not _LANGUAGE.fullmatch(language):
        raise RecognitionError("shazam", f'Invalid Shazam language "{supplied_language or ""}"')
    country = country or "US"
    if not _COUNTRY.fullmatch(country):
        supplied = options.country if options and options.country else country
        raise RecognitionError("shazam", f'Invalid Shazam country "{supplied}"')
    return language.lower(), country.upper()


def _first_uri(actions: Any) -> str | None:
    if not isinstance(actions, list):
        return None
    for action in actions:
        if isinstance(action, dict) and isinstance(action.get("uri"), str):
            return action["uri"]
    return None


def _assign_provider_link(links: dict[str, str], label: str, uri: str | None) -> None:
    if not uri or not uri.startswith("http"):
        return
    name = label.upper()
    if "APPLE" in name:
        links.setdefault("apple", uri)
    elif "SPOTIFY" in name:
        links.setdefault("spotify", uri)
    elif "DEEZER" in name:
        links.setdefault("deezer", uri)
    elif "YOUTUBE" in name:
        links.setdefault("youtube", uri)


def _links_from_track(track: dict[str, Any]) -> dict[str, str]:
    links: dict[str, str] = {}
    hub = track.get("hub") if isinstance(track.get("hub"), dict) else {}
    providers = track.get("providers") if isinstance(track.get("providers"), list) else hub.get("providers") or []
    for provider in providers:
        if not isinstance(provider, dict):
            continue
        uri = _first_uri(provider.get("actions"))
        label = str(provider.get("type") or provider.get("caption") or "")
        _assign_provider_link(links, label, uri)
    options = hub.get("options") if isinstance(hub.get("options"), list) else []
    for option in options:
        if not isinstance(option, dict):
            continue
        uri = _first_uri(option.get("actions"))
        label = str(option.get("providername") or option.get("type") or "")
        _assign_provider_link(links, label, uri)
    for section in track.get("sections") or []:
        if not isinstance(section, dict):
            continue
        youtube = section.get("youtubeurl") or section.get("youtube_url")
        if isinstance(youtube, str) and youtube:
            links.setdefault("youtube", youtube)
    for key, value in (
        ("apple", track.get("apple_music_url")),
        ("spotify", track.get("spotify_uri")),
    ):
        if isinstance(value, str):
            _assign_provider_link(links, key, value)
    return links


def _album_of(track: dict[str, Any]) -> str:
    sections = [section for section in track.get("sections") or [] if isinstance(section, dict)]
    section = next((item for item in sections if item.get("type") == "SONG"), None)
    if section is None and sections:
        section = sections[0]
    if section is None:
        return ""
    metadata = [item for item in section.get("metadata") or [] if isinstance(item, dict)]
    for item in metadata:
        if item.get("title") == "Album":
            return str(item.get("text") or "")
    if metadata:
        return str(metadata[0].get("text") or "")
    return ""


def track_from_shazam_payload(payload: dict[str, Any], include_raw: bool) -> RecognitionResult:
    matches = payload.get("matches")
    track = payload.get("track") if isinstance(payload.get("track"), dict) else None
    title = track.get("title") if track else None
    if not isinstance(matches, list) or not matches or not isinstance(title, str) or not title:
        raise RecognitionError("shazam", "Shazam recognition found no match")
    assert track is not None
    share = track.get("share") if isinstance(track.get("share"), dict) else {}
    images = track.get("images") if isinstance(track.get("images"), dict) else {}
    art = share.get("image") or images.get("coverart") or track.get("photo_url") or ""
    links = _links_from_track(track)
    return RecognitionResult(
        title=title,
        artist=str(track.get("subtitle") or ""),
        album=_album_of(track),
        art=str(art),
        raw=payload if include_raw else None,
        apple=links.get("apple"),
        deezer=links.get("deezer"),
        spotify=links.get("spotify"),
        youtube=links.get("youtube"),
    )


def shazam_search_body(signature: Any, timezone: str) -> dict[str, Any]:
    """ShazamIO's signature timezone is fixed. The request body carries the caller's timezone."""
    from shazamio.converter import Converter

    return Converter.data_search(
        timezone,
        signature.signature.uri,
        signature.signature.samples,
        signature.timestamp,
    )


async def recognize_with_shazamio(data: bytes, options: ShazamOptions | None) -> dict[str, Any]:
    """Fingerprints with ShazamIO and sends ShazamIO's discovery request."""
    try:
        import uuid

        from shazamio import ResponseTrack, Shazam
        from shazamio.misc import ShazamUrl
    except ImportError as error:
        raise RecognitionError(
            "shazam",
            "ShazamIO is not installed. Install the bundled python/ShazamIO checkout.",
        ) from error

    language, country = resolve_shazam_locale(options)
    timezone = ((options.timezone if options and options.timezone else "") or "").strip() or "Europe/Paris"
    try:
        async with Shazam(language=language, endpoint_country=country) as shazam:
            signature = await shazam.core_recognizer.recognize_bytes(value=data)
            payload = await shazam.http_client.request(
                "POST",
                ShazamUrl.SEARCH_FROM_FILE.format(
                    language=language,
                    device=shazam.recognition_device.value,
                    endpoint_country=country,
                    uuid_1=str(uuid.uuid4()).upper(),
                    uuid_2=str(uuid.uuid4()).upper(),
                ),
                headers=shazam.headers(),
                json=shazam_search_body(signature, timezone),
            )
            answer = ResponseTrack.model_validate(payload)
    except RecognitionError:
        raise
    except Exception as error:
        raise RecognitionError("shazam", f"Shazam recognition failed: {error}") from error
    dumped = answer.model_dump()
    if isinstance(dumped, dict):
        return dumped
    raise RecognitionError("shazam", "Shazam recognition failed: unexpected ShazamIO response")


async def recognize_shazam(data: bytes, options: ShazamOptions | None, include_raw: bool) -> RecognitionResult:
    # Validate locale before asking ShazamIO to open a connection.
    resolve_shazam_locale(options)
    payload = await recognize_with_shazamio(data, options)
    return track_from_shazam_payload(payload, include_raw)
