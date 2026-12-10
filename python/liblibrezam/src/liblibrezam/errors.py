from __future__ import annotations

BACKEND_LABELS = {
    "shazam": "Shazam",
    "audd": "AudD",
    "acr": "ACRCloud",
    "tencent": "Tencent",
    "netease": "Netease",
    "kugou": "Kugou",
}


class RecognitionError(Exception):
    """A backend rejected the audio or returned no usable match."""

    def __init__(self, backend: str, message: str) -> None:
        super().__init__(message)
        self.backend = backend


def backend_label(backend: str) -> str:
    return BACKEND_LABELS.get(backend, backend)
