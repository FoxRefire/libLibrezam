from __future__ import annotations

import json
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager
from typing import Any

import httpx

from .errors import RecognitionError, backend_label
from .types import RecognizeOptions


def read_json(status: int, body: bytes, backend: str) -> Any:
    if status < 200 or status >= 300:
        raise RecognitionError(backend, f"{backend_label(backend)} recognition failed ({status})")
    text = body.decode("utf-8", errors="replace").strip()
    if text.startswith("?(") and text.endswith(")"):
        text = text[2:-1]
    try:
        return json.loads(text)
    except json.JSONDecodeError as error:
        raise RecognitionError(backend, f"{backend_label(backend)} returned invalid JSON") from error


@asynccontextmanager
async def open_client(options: RecognizeOptions) -> AsyncIterator[httpx.AsyncClient]:
    if options.client is not None:
        yield options.client
        return
    async with httpx.AsyncClient(timeout=None) as client:
        yield client
