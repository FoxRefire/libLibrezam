from __future__ import annotations

import hashlib
import struct
import time
from typing import Any
from urllib.parse import urlencode

import httpx

from ..audio import decode_mono, float_to_s16le, js_round
from ..errors import RecognitionError
from ..http import read_json
from ..types import KugouOptions, RecognitionResult

ANDROID_KEY = "OIlwieks28dk2k092lksi2UIkp"
DEFAULT_ENDPOINT = "https://gateway.kugou.com/fingerprint.service/v1/music_trackid_mulit"
DEFAULT_APP_ID = 1005
DEFAULT_CLIENT_VERSION = 20489


def md5_hex(data: bytes) -> str:
    return hashlib.md5(data).hexdigest()


def resample_16k_to_8k(pcm: bytes) -> bytes:
    out_samples = len(pcm) // 4
    output = bytearray(out_samples * 2)
    for index in range(out_samples):
        first = struct.unpack_from("<h", pcm, index * 4)[0]
        if index * 4 + 2 < len(pcm):
            second = struct.unpack_from("<h", pcm, index * 4 + 2)[0]
        else:
            second = first
        value = max(-32768, min(32767, js_round((first + second) / 2)))
        struct.pack_into("<h", output, index * 2, value)
    return bytes(output)


def device_identity() -> dict[str, str]:
    dfid = "-"
    mid = str(int(md5_hex(dfid.encode()), 16))
    return {"dfid": dfid, "mid": mid, "uuid": md5_hex(f"{dfid}{mid}".encode())}


def sign_request(params: dict[str, str], body: bytes) -> str:
    params_string = "".join(f"{name}={params[name]}" for name in sorted(params))
    key = ANDROID_KEY.encode()
    return md5_hex(key + params_string.encode() + body + key)


def _album_name(item: dict[str, Any]) -> str:
    album = item.get("album")
    if isinstance(album, list):
        album = album[0] if album else None
    if isinstance(album, str):
        return album
    if isinstance(album, dict):
        return str(album.get("albumname") or album.get("album_name") or album.get("name") or item.get("album_name") or "")
    return str(item.get("album_name") or "")


def map_item(item: dict[str, Any]) -> RecognitionResult | None:
    base_name = item.get("songname") or item.get("song_name") or ""
    if not isinstance(base_name, str) or not base_name:
        return None
    suffix = item.get("songNameSuffix") or item.get("song_name_suffix")
    authors = item.get("authors") if isinstance(item.get("authors"), list) else []
    joined = "、".join(
        str(author.get("name") or author.get("author_name"))
        for author in authors
        if isinstance(author, dict) and (author.get("name") or author.get("author_name"))
    )
    if isinstance(item.get("singername"), str):
        artist = item["singername"]
    elif isinstance(item.get("singer_name"), str):
        artist = item["singer_name"]
    else:
        artist = joined
    cover = item.get("union_cover")
    return RecognitionResult(
        title=f"{base_name} ({suffix})" if isinstance(suffix, str) and suffix else base_name,
        artist=str(artist or ""),
        album=_album_name(item),
        art=cover.replace("{size}", "400") if isinstance(cover, str) else "",
    )


def items_of(response: dict[str, Any]) -> list[dict[str, Any]]:
    data = response.get("data")
    if isinstance(data, list):
        return [item for item in data if isinstance(item, dict)]
    if isinstance(data, dict):
        for key in ("list", "songs"):
            values = data.get(key)
            if isinstance(values, list):
                return [item for item in values if isinstance(item, dict)]
    return []


async def recognize_kugou(
    data: bytes,
    options: KugouOptions | None,
    include_raw: bool,
    client: httpx.AsyncClient,
) -> RecognitionResult:
    pcm = resample_16k_to_8k(float_to_s16le(decode_mono(data, 16000, "kugou")))
    if not pcm:
        raise RecognitionError("kugou", "Kugou recognition found no match")
    now_ms = time.time_ns() // 1_000_000
    device = device_identity()
    params = {
        **device,
        "appid": str(options.app_id if options and options.app_id is not None else DEFAULT_APP_ID),
        "clientver": str(
            options.client_version if options and options.client_version is not None else DEFAULT_CLIENT_VERSION
        ),
        "clienttime": str(now_ms // 1000),
        "fpid": str(now_ms),
        "area_code": "1",
        "include_unpublish": "1",
        "useid": "0",
        "multi_result": "1",
    }
    signature = sign_request(params, pcm)
    query = urlencode([*params.items(), ("signature", signature)])
    endpoint = ((options.endpoint if options and options.endpoint else "") or "").strip() or DEFAULT_ENDPOINT
    response = await client.post(
        f"{endpoint}?{query}",
        content=pcm,
        headers={
            "content-type": "application/octet-stream",
            "dfid": "-",
            "mid": device["mid"],
            "clienttime": params["clienttime"],
            "kg-rc": "1",
            "kg-thash": "5d816a0",
            "kg-rec": "1",
            "kg-rf": "B9EDA08A64250DEFFBCADDEE00F8F25F",
        },
    )
    if response.status_code < 200 or response.status_code >= 300:
        raise RecognitionError("kugou", f"Kugou recognition failed ({response.status_code})")
    payload = read_json(response.status_code, response.content, "kugou")
    if not isinstance(payload, dict):
        raise RecognitionError("kugou", "Kugou recognition found no match")
    song = next((mapped for item in items_of(payload) if (mapped := map_item(item)) is not None), None)
    if payload.get("status") != 1 or song is None:
        message = payload.get("error_msg") or payload.get("msg") or "Kugou recognition found no match"
        raise RecognitionError("kugou", str(message))
    song.raw = payload if include_raw else None
    return song
