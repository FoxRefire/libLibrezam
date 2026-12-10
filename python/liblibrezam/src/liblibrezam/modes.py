from __future__ import annotations

from .errors import RecognitionError
from .types import MatchMode

_MODES = {"original", "humming", "both"}


def resolve_mode(mode: str | None, backend: str) -> MatchMode:
    if mode is None:
        return "both"
    if mode in _MODES:
        return mode  # type: ignore[return-value]
    raise RecognitionError(backend, f'Unsupported mode "{mode}". Use "original", "humming", or "both".')
