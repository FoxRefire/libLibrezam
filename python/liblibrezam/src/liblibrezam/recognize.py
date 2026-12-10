from __future__ import annotations

from .backends.acr import recognize_acr
from .backends.audd import recognize_audd
from .backends.kugou import recognize_kugou
from .backends.netease import assert_netease_options, recognize_netease
from .backends.shazam import recognize_shazam
from .backends.tencent import recognize_tencent
from .audio import load_audio_bytes
from .errors import RecognitionError
from .http import open_client
from .modes import resolve_mode
from .streaming import add_stream_links
from .types import BACKENDS, AudioInput, BackendName, RecognitionResult, RecognizeOptions

_ALIASES: dict[str, BackendName] = {
    "shazam": "shazam",
    "audd": "audd",
    "acr": "acr",
    "acrcloud": "acr",
    "tencent": "tencent",
    "qq": "tencent",
    "qqmusic": "tencent",
    "netease": "netease",
    "ncm": "netease",
    "kugou": "kugou",
    "kg": "kugou",
}


def resolve_backend(backend: str) -> BackendName:
    resolved = _ALIASES.get(backend.strip().lower())
    if resolved is None:
        names = ", ".join(BACKENDS)
        raise RecognitionError(backend, f'Unknown backend "{backend}". Expected one of: {names}.')
    return resolved


def _validate(backend: BackendName, options: RecognizeOptions) -> None:
    if backend == "audd" and not (options.audd.api_token.strip() if options.audd else ""):
        raise RecognitionError("audd", "AudD requires options.audd.api_token")
    if backend == "acr":
        acr = options.acr
        if not acr or not acr.host.strip() or not acr.access_key.strip() or not acr.access_secret.strip():
            raise RecognitionError(
                "acr",
                "ACRCloud requires options.acr.host, options.acr.access_key, and options.acr.access_secret. This library does not include default ACR credentials.",
            )
        resolve_mode(acr.mode, "acr")
    if backend == "tencent":
        resolve_mode(options.tencent.mode if options.tencent else None, "tencent")
    if backend == "netease":
        assert_netease_options(options)


async def recognize(
    audio: AudioInput,
    backend: str,
    options: RecognizeOptions | None = None,
) -> RecognitionResult:
    """Recognize music in `audio` with one Librezam backend.

    `audio` is a filesystem path or the file bytes. Every backend returns the same
    title, artist, album, artwork, and streaming-link fields. Shazam fingerprints
    go through PyPI shazamio. Netease fingerprints go through `netease.proxy_url` only.
    """
    options = options or RecognizeOptions()
    name = resolve_backend(backend)
    _validate(name, options)
    data = load_audio_bytes(audio)
    if len(data) == 0:
        raise RecognitionError(name, "Audio is empty")

    if name == "shazam":
        track = await recognize_shazam(data, options.shazam, options.include_raw)
    else:
        async with open_client(options) as client:
            if name == "audd":
                track = await recognize_audd(data, options.audd, options.include_raw, client)
            elif name == "acr":
                track = await recognize_acr(data, options.acr, options.include_raw, client)
            elif name == "tencent":
                track = await recognize_tencent(data, options.tencent, options.include_raw, client)
            elif name == "netease":
                track = await recognize_netease(data, options, client)
            else:
                track = await recognize_kugou(data, options.kugou, options.include_raw, client)

    if options.streaming_links:
        add_stream_links(track)
    track.backend = name
    return track
