from __future__ import annotations

import base64
import hashlib
import hmac
import struct
import unittest
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit

import httpx

from liblibrezam import (
    RecognitionError,
    RecognizeOptions,
    ShazamOptions,
    AcrOptions,
    AuddOptions,
    KugouOptions,
    NeteaseOptions,
    TencentOptions,
    recognize,
    resolve_backend,
)
from liblibrezam.audio import float_to_s16le, resample_linear
from liblibrezam.backends.acr import acr_signature, js_timestamp
from liblibrezam.backends.kugou import device_identity, sign_request
from liblibrezam.backends.shazam import resolve_shazam_locale, shazam_search_body, track_from_shazam_payload
from liblibrezam.streaming import encode_uri_component


def wav_bytes(samples: list[int], rate: int = 48000) -> bytes:
    data = struct.pack("<" + "h" * len(samples), *samples)
    fmt = struct.pack("<HHIIHH", 1, 1, rate, rate * 2, 2, 16)
    chunks = b"fmt " + struct.pack("<I", len(fmt)) + fmt + b"data" + struct.pack("<I", len(data)) + data
    return b"RIFF" + struct.pack("<I", 4 + len(chunks)) + b"WAVE" + chunks


def client_for(handler):
    return httpx.AsyncClient(transport=httpx.MockTransport(handler), timeout=None)


class LibraryTests(unittest.IsolatedAsyncioTestCase):
    def test_backend_aliases(self) -> None:
        self.assertEqual(resolve_backend("QQMusic"), "tencent")
        self.assertEqual(resolve_backend(" ncm "), "netease")
        with self.assertRaises(RecognitionError) as caught:
            resolve_backend("spotify")
        self.assertEqual(caught.exception.backend, "spotify")

    def test_shazam_locale(self) -> None:
        self.assertEqual(resolve_shazam_locale(None), ("en", "US"))
        self.assertEqual(resolve_shazam_locale(ShazamOptions(language="ja-JP")), ("ja", "JP"))
        self.assertEqual(
            resolve_shazam_locale(ShazamOptions(language="ja_jp", country="fr")),
            ("ja", "FR"),
        )
        with self.assertRaises(RecognitionError):
            resolve_shazam_locale(ShazamOptions(language="1"))
        with self.assertRaises(RecognitionError):
            resolve_shazam_locale(ShazamOptions(country="JPN"))

    def test_resample_and_pcm(self) -> None:
        self.assertEqual(resample_linear([0.0, 1.0], 2, 4), [0.0, 0.5, 1.0, 1.0])
        self.assertEqual(float_to_s16le([0.0, 1.0, -1.0]), struct.pack("<hhh", 0, 32767, -32767))

    def test_uri_component_matches_javascript(self) -> None:
        self.assertEqual(encode_uri_component("あ a"), "%E3%81%82%20a")
        self.assertEqual(encode_uri_component("hello-world_~!*()'"), "hello-world_~!*()'")

    def test_shazam_payload_mapping(self) -> None:
        result = track_from_shazam_payload(
            {
                "matches": [{"id": "1"}],
                "track": {
                    "title": "Arrival",
                    "subtitle": "Steve",
                    "share": {"image": "https://example/share.jpg"},
                    "images": {"coverart": "https://example/cover.jpg"},
                    "apple_music_url": "https://music.apple.com/song/1",
                    "spotify_uri": "spotify:track:abc",
                    "providers": [
                        {
                            "type": "SPOTIFY",
                            "actions": [{"uri": "https://open.spotify.com/track/abc"}],
                        }
                    ],
                    "sections": [
                        {"type": "SONG", "metadata": [{"title": "Album", "text": "Transformers"}]},
                        {"type": "VIDEO", "youtube_url": "https://www.youtube.com/watch?v=xyz"},
                    ],
                },
            },
            include_raw=False,
        )
        self.assertEqual(result.title, "Arrival")
        self.assertEqual(result.album, "Transformers")
        self.assertEqual(result.art, "https://example/share.jpg")
        self.assertEqual(result.spotify, "https://open.spotify.com/track/abc")
        self.assertEqual(result.youtube, "https://www.youtube.com/watch?v=xyz")
        self.assertIsNone(result.raw)

    def test_device_identity_and_signature(self) -> None:
        identity = device_identity()
        self.assertEqual(identity["mid"], "68358509610070717889884130747296293671")
        body = b"\x01\x02"
        params = {"b": "2", "a": "1"}
        expected = hashlib.md5(b"OIlwieks28dk2k092lksi2UIkp" + b"a=1b=2" + body + b"OIlwieks28dk2k092lksi2UIkp").hexdigest()
        self.assertEqual(sign_request(params, body), expected)

    def test_acr_signature_is_hmac_sha1(self) -> None:
        timestamp = js_timestamp(1_700_000_000_120)
        self.assertEqual(timestamp, "1700000000.12")
        payload = "POST\n/v1/identify\nkey\naudio\n1\n1700000000.12"
        digest = hmac.new(b"secret", payload.encode(), hashlib.sha1).digest()
        self.assertEqual(acr_signature("key", "secret", timestamp), base64.b64encode(digest).decode())

    async def test_rejects_empty_audio_and_missing_credentials(self) -> None:
        with self.assertRaises(RecognitionError) as caught:
            await recognize(b"", "audd", RecognizeOptions(audd=AuddOptions(api_token="token")))
        self.assertEqual(caught.exception.backend, "audd")
        with self.assertRaises(RecognitionError):
            await recognize(b"x", "acr", RecognizeOptions())
        with self.assertRaises(RecognitionError):
            await recognize(b"x", "netease", RecognizeOptions(netease=NeteaseOptions(proxy_url="ftp://example.com")))

    async def test_shazamio_signature_keeps_the_requested_timezone(self) -> None:
        from shazamio import Shazam

        async with Shazam() as shazam:
            signature = await shazam.core_recognizer.recognize_bytes(value=wav_bytes([0, 1000, -1000, 0] * 50, rate=16000))
        body = shazam_search_body(signature, "Asia/Tokyo")
        self.assertEqual(body["timezone"], "Asia/Tokyo")
        self.assertTrue(str(body["signature"]["uri"]).startswith("data:audio/vnd.shazam.sig;base64,"))

    async def test_shazam_backend_uses_shazamio(self) -> None:
        async def fake(data: bytes, options: ShazamOptions | None) -> dict:
            self.assertEqual(data, b"clip")
            assert options is not None
            self.assertEqual(options.language, "ja-JP")
            self.assertEqual(options.timezone, "Asia/Tokyo")
            return {
                "matches": [{"id": "1"}],
                "track": {
                    "title": "Song",
                    "subtitle": "Artist",
                    "sections": [{"type": "SONG", "metadata": [{"title": "Album", "text": "LP"}]}],
                },
            }

        with patch("liblibrezam.backends.shazam.recognize_with_shazamio", new=fake):
            result = await recognize(
                b"clip",
                "shazam",
                RecognizeOptions(
                    shazam=ShazamOptions(language="ja-JP", timezone="Asia/Tokyo"),
                    streaming_links=True,
                ),
            )
        self.assertEqual(result.backend, "shazam")
        self.assertEqual(result.album, "LP")
        self.assertIn("Song%20Artist", result.spotify or "")
        self.assertTrue((result.apple or "").startswith("https://music.apple.com/search"))
        self.assertEqual(result.lrclib, "https://lrclib.net/search/Song%20Artist")

    async def test_audd_and_acr(self) -> None:
        seen: list[httpx.Request] = []

        def handler(request: httpx.Request) -> httpx.Response:
            seen.append(request)
            if "audd" in str(request.url):
                return httpx.Response(
                    200,
                    json={
                        "status": "success",
                        "result": {
                            "title": "Audd Song",
                            "artist": "A",
                            "album": "B",
                            "song_link": "https://audd/song",
                            "spotify": {"external_urls": {"spotify": "https://open.spotify.com/track/1"}},
                        },
                    },
                )
            return httpx.Response(
                200,
                json={
                    "status": {"msg": "success"},
                    "metadata": {
                        "humming": [
                            {
                                "title": "Hum",
                                "artists": [{"name": "H"}],
                                "album": {"name": "Ha"},
                                "external_metadata": {"youtube": {"vid": "yt"}},
                            }
                        ]
                    },
                },
            )

        options = RecognizeOptions(
            client=client_for(handler),
            audd=AuddOptions(api_token="token"),
            acr=AcrOptions(host="https://identify.example/root", access_key="key", access_secret="secret", mode="humming"),
            streaming_links=False,
        )
        audd = await recognize(b"audio-bytes", "audd", options)
        self.assertEqual(audd.title, "Audd Song")
        self.assertEqual(audd.art, "https://audd/song?thumb")
        self.assertEqual(audd.spotify, "https://open.spotify.com/track/1")
        self.assertIsNone(audd.youtube)
        acr = await recognize(b"audio-bytes", "acrcloud", options)
        self.assertEqual(acr.title, "Hum")
        self.assertEqual(acr.youtube, "https://www.youtube.com/watch?v=yt")
        self.assertTrue(str(seen[1].url).startswith("https://identify.example/root/v1/identify"))

    async def test_tencent_falls_back_to_humming(self) -> None:
        calls: list[str] = []

        def handler(request: httpx.Request) -> httpx.Response:
            fp_type = parse_qs(urlsplit(str(request.url)).query)["fpType"][0]
            calls.append(fp_type)
            if fp_type == "5":
                return httpx.Response(200, json={"message": "not_match", "songlist": []})
            name = base64.b64encode("青".encode()).decode()
            return httpx.Response(
                200,
                json={"songlist": [{"songname": name, "singername": name, "albumname": name, "albummid": "MID"}]},
            )

        result = await recognize(
            wav_bytes([0, 1000, -1000, 0], rate=8000),
            "qq",
            RecognizeOptions(client=client_for(handler), tencent=TencentOptions(mode="both"), streaming_links=False),
        )
        self.assertEqual(calls, ["5", "4"])
        self.assertEqual(result.title, "青")
        self.assertIn("MID", result.art)

    async def test_netease_proxy_fingerprint_and_finished_result(self) -> None:
        audio = wav_bytes([0, 0, 0, 0], rate=48000)
        calls: list[httpx.Request] = []

        def fingerprint_handler(request: httpx.Request) -> httpx.Response:
            calls.append(request)
            if "music.163.com" in str(request.url):
                body = request.content.decode()
                self.assertIn("rawdata=abc", body)
                self.assertIn("algorithmCode=shazam_v2", body)
                return httpx.Response(
                    200,
                    json={"data": {"result": [{"song": {"name": "Proxy", "artists": [{"name": "N"}], "album": {"name": "Al", "picUrl": "https://pic"}}}]}},
                )
            self.assertEqual(request.headers["content-type"], "application/octet-stream")
            self.assertEqual(len(request.content), 16)
            return httpx.Response(200, json={"fingerprint": "abc"})

        fingerprinted = await recognize(
            audio,
            "netease",
            RecognizeOptions(
                client=client_for(fingerprint_handler),
                netease=NeteaseOptions(proxy_url="https://proxy.example/fp"),
                streaming_links=False,
                include_raw=True,
            ),
        )
        self.assertEqual(fingerprinted.title, "Proxy")
        self.assertEqual(fingerprinted.art, "https://pic")
        self.assertEqual(fingerprinted.raw[0]["song"]["name"], "Proxy")

        def result_handler(request: httpx.Request) -> httpx.Response:
            return httpx.Response(200, json=[{"song": {"name": "Done", "artists": [{"name": "D"}], "album": {}}}])

        finished = await recognize(
            audio,
            "ncm",
            RecognizeOptions(
                client=client_for(result_handler),
                netease=NeteaseOptions(proxy_url="https://proxy.example/full"),
                streaming_links=False,
            ),
        )
        self.assertEqual(finished.title, "Done")
        self.assertEqual(len(calls), 2)

    async def test_netease_rejects_a_proxy_that_returns_neither(self) -> None:
        def handler(request: httpx.Request) -> httpx.Response:
            return httpx.Response(200, content=b'{"foo":1}')

        with self.assertRaises(RecognitionError) as caught:
            await recognize(
                wav_bytes([0], rate=48000),
                "netease",
                RecognizeOptions(client=client_for(handler), netease=NeteaseOptions(proxy_url="https://proxy.example")),
            )
        self.assertIn("not a fingerprint", str(caught.exception))

    async def test_kugou_signs_the_pcm_body(self) -> None:
        captured: dict[str, object] = {}

        def handler(request: httpx.Request) -> httpx.Response:
            captured["url"] = str(request.url)
            captured["body"] = request.content
            return httpx.Response(
                200,
                json={
                    "status": 1,
                    "data": [
                        {
                            "songname": "Track",
                            "songNameSuffix": "Live",
                            "authors": [{"author_name": "One"}, {"name": "Two"}],
                            "album": {"name": "Record"},
                            "union_cover": "https://img/{size}/cover.jpg",
                        }
                    ],
                },
            )

        result = await recognize(
            wav_bytes([0, 1, 2, 3], rate=16000),
            "kg",
            RecognizeOptions(
                client=client_for(handler),
                kugou=KugouOptions(endpoint="https://kugou.example/fp"),
                streaming_links=False,
            ),
        )
        self.assertEqual(result.title, "Track (Live)")
        self.assertEqual(result.artist, "One、Two")
        self.assertEqual(result.album, "Record")
        self.assertEqual(result.art, "https://img/400/cover.jpg")
        query = parse_qs(urlsplit(str(captured["url"])).query)
        self.assertEqual(query["mid"][0], device_identity()["mid"])
        self.assertEqual(query["signature"][0], sign_request({key: values[0] for key, values in query.items() if key != "signature"}, captured["body"]))  # type: ignore[arg-type]


if __name__ == "__main__":
    unittest.main()
