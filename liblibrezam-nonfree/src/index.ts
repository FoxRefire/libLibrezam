import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'
import {
    recognize as recognizeFree,
    type AudioInput,
    type NeteaseFingerprintAudio,
    type RecognitionResult,
    type RecognizeOptions
} from 'liblibrezam'

const require = createRequire(import.meta.url)
const vendorPath = fileURLToPath(new URL('../vendor/sandbox.bundle.cjs', import.meta.url))

interface FingerprintAudio {
    sampleRate: number
    getChannelData(channel: number): Float32Array
}

interface NeteaseUtils {
    Encode(audio: FingerprintAudio, from: number, len: number, channel?: number): Promise<string>
}

let utils: NeteaseUtils | undefined

function neteaseUtils(): NeteaseUtils {
    utils ??= require(vendorPath) as NeteaseUtils
    return utils
}

async function quietBlobLogs<T>(run: () => Promise<T>): Promise<T> {
    const log = console.log
    const warn = console.warn
    console.log = () => undefined
    console.warn = () => undefined
    try {
        return await run()
    } finally {
        console.log = log
        console.warn = warn
    }
}

/** Pad so the encoder can read `duration` seconds at the 8 kHz to 48 kHz stride it expects. */
export function padNeteaseSamples(samples: Float32Array, duration: number): Float32Array {
    const steps = Math.max(1, Math.ceil(duration * 8000))
    const needed = Math.ceil((steps - 1) * (48000 / 8000) + 1)
    if (samples.length >= needed) return samples
    const padded = new Float32Array(needed)
    padded.set(samples.subarray(0, samples.length))
    return padded
}

/**
 * Create a NetEase fingerprint locally with the proprietary blob in `vendor/`.
 * `audio.samples` must be mono PCM at 48 kHz.
 */
export async function createNeteaseFingerprint(audio: NeteaseFingerprintAudio): Promise<string> {
    if (audio.sampleRate !== 48000) {
        throw new Error('Netease fingerprint audio must be mono PCM at 48 kHz')
    }
    const duration = audio.duration > 0 ? audio.duration : 6
    const samples = padNeteaseSamples(audio.samples, duration)
    return quietBlobLogs(() => neteaseUtils().Encode({
        sampleRate: 48000,
        getChannelData(channel: number) {
            if (channel !== 0) throw new Error('Netease fingerprint audio is mono')
            return samples
        }
    }, 0, duration, 0))
}

/**
 * Same entry point as `liblibrezam`, except Netease fingerprints are created locally.
 * A `proxyUrl` in the options is not used for that backend.
 */
export async function recognize(audio: AudioInput, backend: string, options: RecognizeOptions = {}): Promise<RecognitionResult> {
    const name = backend.trim().toLowerCase()
    if (name !== 'netease' && name !== 'ncm') return recognizeFree(audio, backend, options)
    const duration = options.netease?.duration ?? 6
    return recognizeFree(audio, backend, {
        ...options,
        netease: {
            ...options.netease,
            duration,
            encode: pcm => createNeteaseFingerprint({ ...pcm, duration: pcm.duration ?? duration })
        }
    })
}

export { RecognitionError, BACKENDS, STREAMING_PROVIDERS, resolveBackend } from 'liblibrezam'
export type {
    AcrOptions,
    AuddOptions,
    AudioInput,
    BackendName,
    KugouOptions,
    MatchMode,
    NeteaseFingerprintAudio,
    NeteaseOptions,
    RecognitionResult,
    RecognizeOptions,
    ShazamOptions,
    TencentOptions
} from 'liblibrezam'
