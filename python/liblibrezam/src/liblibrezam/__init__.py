"""Normalized music recognition for the Librezam backends."""

from .errors import RecognitionError
from .recognize import recognize, resolve_backend
from .streaming import STREAMING_PROVIDERS
from .types import (
    BACKENDS,
    AcrOptions,
    AuddOptions,
    AudioInput,
    BackendName,
    KugouOptions,
    MatchMode,
    NeteaseOptions,
    RecognitionResult,
    RecognizeOptions,
    ShazamOptions,
    TencentOptions,
)

__all__ = [
    "BACKENDS",
    "STREAMING_PROVIDERS",
    "AcrOptions",
    "AuddOptions",
    "AudioInput",
    "BackendName",
    "KugouOptions",
    "MatchMode",
    "NeteaseOptions",
    "RecognitionError",
    "RecognitionResult",
    "RecognizeOptions",
    "ShazamOptions",
    "TencentOptions",
    "recognize",
    "resolve_backend",
]
