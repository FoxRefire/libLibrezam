from __future__ import annotations

from dataclasses import dataclass
from urllib.parse import quote

from .types import RecognitionResult


@dataclass(frozen=True)
class StreamingProvider:
    name: str
    url: str


STREAMING_PROVIDERS: dict[str, StreamingProvider] = {
    "apple": StreamingProvider("Apple Music", "https://music.apple.com/search?term=$s"),
    "deezer": StreamingProvider("Deezer", "https://www.deezer.com/search/$s"),
    "spotify": StreamingProvider("Spotify", "https://open.spotify.com/search/$s"),
    "youtube": StreamingProvider("YouTube", "https://www.youtube.com/results?search_query=$s"),
    "youtube_music": StreamingProvider("YouTube Music", "https://music.youtube.com/search?q=$s"),
    "kkbox": StreamingProvider("KKBOX", "https://www.kkbox.com/tw/tc/search.php?word=$s"),
    "soundcloud": StreamingProvider("SoundCloud", "https://soundcloud.com/search?q=$s"),
    "tidal": StreamingProvider("Tidal", "https://tidal.com/search?q=$s"),
    "beatport": StreamingProvider("Beatport", "https://www.beatport.com/de/search?q=$s"),
    "qq_music": StreamingProvider("QQ Music", "https://y.qq.com/n/ryqq/search?w=$s"),
    "netease_music": StreamingProvider("Netease Music", "https://music.163.com/#/search/m/?s=$s"),
    "google_search": StreamingProvider("Google Search", "https://www.google.com/search?q=$s"),
    "duckduckgo_search": StreamingProvider("DuckDuckGo Search", "https://duckduckgo.com/?q=$s"),
    "musicbrainz": StreamingProvider(
        "MusicBrainz", "https://musicbrainz.org/search?query=$s&type=recording"
    ),
    "lrclib": StreamingProvider("LRCLIB", "https://lrclib.net/search/$s"),
}

# encodeURIComponent leaves these characters alone.
_URI_SAFE = "-_.!~*'()"


def encode_uri_component(value: str) -> str:
    return quote(value, safe=_URI_SAFE)


def add_stream_links(result: RecognitionResult) -> RecognitionResult:
    query = encode_uri_component(f"{result.title} {result.artist}".strip())
    for key, provider in STREAMING_PROVIDERS.items():
        if not getattr(result, key):
            setattr(result, key, provider.url.replace("$s", query))
    return result
