from __future__ import annotations

import array
import math
import os
import struct
import subprocess
import sys
from pathlib import Path

from .errors import RecognitionError
from .types import AudioInput


def load_audio_bytes(audio: AudioInput) -> bytes:
    if isinstance(audio, (bytes, bytearray, memoryview)):
        return bytes(audio)
    if isinstance(audio, (str, os.PathLike)):
        return Path(audio).read_bytes()
    raise TypeError("Audio must be a file path or bytes")


def js_round(value: float) -> int:
    """Match JavaScript `Math.round`, which breaks ties toward +infinity."""
    return math.floor(value + 0.5)


def resample_linear(samples: list[float], from_rate: int, to_rate: int) -> list[float]:
    if from_rate == to_rate:
        return samples
    out_length = max(0, math.floor(len(samples) * to_rate / from_rate))
    if out_length == 0 or not samples:
        return []
    ratio = from_rate / to_rate
    output: list[float] = []
    last = len(samples) - 1
    for index in range(out_length):
        position = index * ratio
        sample_index = math.floor(position)
        fraction = position - sample_index
        start = samples[sample_index] if sample_index < len(samples) else 0.0
        end_index = min(sample_index + 1, last)
        end = samples[end_index] if end_index >= 0 else start
        output.append(start + (end - start) * fraction)
    return output


def _mix(channels: list[list[float]]) -> list[float]:
    if not channels:
        return []
    if len(channels) == 1:
        return channels[0]
    width = len(channels[0])
    mixed = [0.0] * width
    for channel in channels:
        for index, sample in enumerate(channel[:width]):
            mixed[index] += sample
    scale = len(channels)
    return [sample / scale for sample in mixed]


def _pcm_channels(body: bytes, channels: int, bits: int, audio_format: int) -> list[list[float]] | None:
    if channels <= 0:
        return None
    if audio_format == 1 and bits == 16:
        count = len(body) // 2
        values = struct.unpack("<" + "h" * count, body[: count * 2])
        scale = 32768.0
        frames = [value / scale for value in values]
    elif audio_format == 1 and bits == 8:
        frames = [(byte - 128) / 128.0 for byte in body]
    elif audio_format == 3 and bits == 32:
        count = len(body) // 4
        frames = list(struct.unpack("<" + "f" * count, body[: count * 4]))
    else:
        return None
    usable = len(frames) - (len(frames) % channels)
    split = [frames[offset:usable:channels] for offset in range(channels)]
    return split


def parse_wav(data: bytes) -> tuple[list[float], int] | None:
    """Decode a PCM or float WAV file. Other containers return None."""
    if len(data) < 12 or data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        return None
    offset = 12
    fmt: bytes | None = None
    pcm: bytes | None = None
    while offset + 8 <= len(data):
        chunk_id = data[offset : offset + 4]
        size = int.from_bytes(data[offset + 4 : offset + 8], "little")
        start = offset + 8
        end = start + size
        if end > len(data):
            return None
        body = data[start:end]
        if chunk_id == b"fmt " and len(body) >= 16:
            fmt = body
        elif chunk_id == b"data":
            pcm = body
        offset = end + (size & 1)
    if fmt is None or pcm is None:
        return None
    audio_format, channels, rate, _byte_rate, _align, bits = struct.unpack_from("<HHIIHH", fmt)
    if rate <= 0:
        return None
    split = _pcm_channels(pcm, channels, bits, audio_format)
    if split is None:
        return None
    return _mix(split), rate


def _floats_from_f32le(raw: bytes) -> list[float]:
    count = len(raw) // 4
    samples = array.array("f")
    samples.frombytes(raw[: count * 4])
    if sys.byteorder != "little":
        samples.byteswap()
    return list(samples)


def decode_with_ffmpeg(data: bytes, sample_rate: int, backend: str) -> list[float]:
    command = [
        "ffmpeg",
        "-hide_banner",
        "-loglevel",
        "error",
        "-i",
        "pipe:0",
        "-f",
        "f32le",
        "-ac",
        "1",
        "-ar",
        str(sample_rate),
        "pipe:1",
    ]
    try:
        completed = subprocess.run(command, input=data, capture_output=True, check=False)
    except FileNotFoundError as error:
        raise RecognitionError(backend, "Failed to decode audio") from error
    if completed.returncode != 0 or not completed.stdout:
        raise RecognitionError(backend, "Failed to decode audio")
    return _floats_from_f32le(completed.stdout)


def decode_mono(data: bytes, sample_rate: int, backend: str) -> list[float]:
    parsed = parse_wav(data)
    if parsed is None:
        samples = decode_with_ffmpeg(data, sample_rate, backend)
    else:
        decoded, decoded_rate = parsed
        samples = resample_linear(decoded, decoded_rate, sample_rate)
    if not samples:
        raise RecognitionError(backend, "Failed to decode audio")
    return samples


def float_to_s16le(samples: list[float]) -> bytes:
    output = bytearray(len(samples) * 2)
    for index, sample in enumerate(samples):
        value = max(-32768, min(32767, js_round(sample * 32767)))
        struct.pack_into("<h", output, index * 2, value)
    return bytes(output)


def float32_le(samples: list[float]) -> bytes:
    output = array.array("f", samples)
    if sys.byteorder != "little":
        output.byteswap()
    return output.tobytes()
