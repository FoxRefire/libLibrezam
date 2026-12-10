import { loadAudioBytes } from './audio.js'
import { recognizeAcr } from './backends/acr.js'
import { recognizeAudd } from './backends/audd.js'
import { recognizeKugou } from './backends/kugou.js'
import { assertNeteaseOptions, recognizeNetease } from './backends/netease.js'
import { recognizeShazam } from './backends/shazam.js'
import { recognizeTencent } from './backends/tencent.js'
import { RecognitionError } from './errors.js'
import { resolveMode } from './modes.js'
import { addStreamLinks } from './streaming.js'
import { BACKENDS, type AudioInput, type BackendName, type RecognitionResult, type RecognizeOptions } from './types.js'

const ALIASES: Record<string, BackendName> = {
    shazam: 'shazam',
    audd: 'audd',
    acr: 'acr',
    acrcloud: 'acr',
    tencent: 'tencent',
    qq: 'tencent',
    qqmusic: 'tencent',
    netease: 'netease',
    ncm: 'netease',
    kugou: 'kugou',
    kg: 'kugou'
}

export function resolveBackend(backend: string): BackendName {
    const resolved = ALIASES[backend.trim().toLowerCase()]
    if (!resolved) {
        throw new RecognitionError(backend, `Unknown backend "${backend}". Expected one of: ${BACKENDS.join(', ')}.`)
    }
    return resolved
}

function validate(backend: BackendName, options: RecognizeOptions) {
    if (backend === 'audd' && !options.audd?.apiToken?.trim()) {
        throw new RecognitionError('audd', 'AudD requires options.audd.apiToken')
    }
    if (backend === 'acr') {
        const acr = options.acr
        if (!acr?.host?.trim() || !acr.accessKey?.trim() || !acr.accessSecret?.trim()) {
            throw new RecognitionError('acr', 'ACRCloud requires options.acr.host, options.acr.accessKey, and options.acr.accessSecret. This library does not include default ACR credentials.')
        }
        resolveMode(acr.mode, 'acr')
    }
    if (backend === 'tencent') resolveMode(options.tencent?.mode, 'tencent')
    if (backend === 'netease') assertNeteaseOptions(options)
}

/**
 * Recognize music in `audio` with one Librezam backend.
 *
 * `audio` may be a filesystem path, `Blob`, `Uint8Array` (including a Node.js `Buffer`), or `ArrayBuffer`.
 * The returned title, artist, album, artwork, and streaming links use the same shape for every backend.
 */
export async function recognize(audio: AudioInput, backend: string, options: RecognizeOptions = {}): Promise<RecognitionResult> {
    const name = resolveBackend(backend)
    validate(name, options)
    const fetchImpl = options.fetch ?? globalThis.fetch
    if (typeof fetchImpl !== 'function') throw new RecognitionError(name, 'global fetch is not available')
    const bytes = await loadAudioBytes(audio)
    if (bytes.byteLength === 0) throw new RecognitionError(name, 'Audio is empty')

    const track = name === 'shazam' ? await recognizeShazam(bytes, options, fetchImpl)
        : name === 'audd' ? await recognizeAudd(bytes, options, fetchImpl)
        : name === 'acr' ? await recognizeAcr(bytes, options, fetchImpl)
        : name === 'tencent' ? await recognizeTencent(bytes, options, fetchImpl)
        : name === 'netease' ? await recognizeNetease(bytes, options, fetchImpl)
        : await recognizeKugou(bytes, options, fetchImpl)

    if (options.streamingLinks !== false) addStreamLinks(track)
    return { ...track, backend: name }
}
