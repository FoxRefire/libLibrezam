import { RecognitionError } from './errors.js'
import type { AudioInput, BackendName } from './types.js'

interface DecodedAudio {
    sampleRate: number
    numberOfChannels: number
    length: number
    getChannelData(channel: number): Float32Array
}

interface AudioContextLike {
    decodeAudioData(buffer: ArrayBuffer): Promise<DecodedAudio>
    close?: () => Promise<void> | void
}

interface OfflineAudioContextConstructor {
    new (options: { numberOfChannels: number, length: number, sampleRate: number }): AudioContextLike
}

let nodeOfflineAudioContext: Promise<OfflineAudioContextConstructor> | undefined

export function ownedBytes(bytes: Uint8Array): Uint8Array<ArrayBuffer> {
    const copy = new Uint8Array(bytes.byteLength)
    copy.set(bytes)
    return copy
}

function copyBytes(bytes: Uint8Array): Uint8Array {
    const copy = new Uint8Array(bytes.byteLength)
    copy.set(bytes)
    return copy
}

export async function loadAudioBytes(input: AudioInput): Promise<Uint8Array> {
    if (typeof input === 'string') {
        try {
            const { readFile } = await import('node:fs/promises')
            return copyBytes(await readFile(input))
        } catch (error) {
            const code = (error as NodeJS.ErrnoException).code
            if (code === 'ERR_MODULE_NOT_FOUND' || code === 'ERR_UNSUPPORTED_NODE_MODULES_TYPE_STRIPPING') {
                throw new TypeError('File paths can only be read in Node.js')
            }
            throw error
        }
    }
    if (typeof Blob !== 'undefined' && input instanceof Blob) {
        return new Uint8Array(await input.arrayBuffer())
    }
    if (input instanceof Uint8Array) return copyBytes(input)
    if (input instanceof ArrayBuffer) return new Uint8Array(input.slice(0))
    throw new TypeError('Audio must be a file path, Blob, Uint8Array, or ArrayBuffer')
}

async function loadNodeOfflineAudioContext(): Promise<OfflineAudioContextConstructor> {
    const imported = await import('node-web-audio-api') as {
        OfflineAudioContext?: OfflineAudioContextConstructor
        default?: { OfflineAudioContext?: OfflineAudioContextConstructor }
    }
    const Context = imported.OfflineAudioContext ?? imported.default?.OfflineAudioContext
    if (!Context) throw new Error('node-web-audio-api did not provide OfflineAudioContext')
    return Context
}

export async function createAudioContext(sampleRate?: number): Promise<AudioContextLike> {
    const options = { numberOfChannels: 1, length: 1, sampleRate: sampleRate ?? 48000 }
    const globalContext = (globalThis as { OfflineAudioContext?: OfflineAudioContextConstructor }).OfflineAudioContext
    if (typeof globalContext === 'function') return new globalContext(options)
    nodeOfflineAudioContext ??= loadNodeOfflineAudioContext()
    const Context = await nodeOfflineAudioContext
    return new Context(options)
}

function mixToMono(audio: DecodedAudio): Float32Array {
    const channels: Float32Array[] = []
    for (let channel = 0; channel < audio.numberOfChannels; channel++) {
        channels.push(audio.getChannelData(channel))
    }
    const mono = new Float32Array(audio.length)
    for (let index = 0; index < audio.length; index++) {
        let sum = 0
        for (const channel of channels) sum += channel[index]
        mono[index] = sum / audio.numberOfChannels
    }
    return mono
}

export function resampleLinear(input: Float32Array, fromRate: number, toRate: number): Float32Array {
    if (fromRate === toRate) return input
    const outLength = Math.max(0, Math.floor(input.length * toRate / fromRate))
    const output = new Float32Array(outLength)
    const ratio = fromRate / toRate
    for (let index = 0; index < outLength; index++) {
        const position = index * ratio
        const sampleIndex = Math.floor(position)
        const fraction = position - sampleIndex
        const start = input[sampleIndex] ?? 0
        const end = input[Math.min(sampleIndex + 1, input.length - 1)] ?? start
        output[index] = start + (end - start) * fraction
    }
    return output
}

export async function decodeMono(bytes: Uint8Array, sampleRate: number, backend: BackendName): Promise<Float32Array> {
    const context = await createAudioContext(sampleRate)
    try {
        let decoded: DecodedAudio
        try {
            decoded = await context.decodeAudioData(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer)
        } catch (error) {
            throw new RecognitionError(backend, 'Failed to decode audio', { cause: error })
        }
        return resampleLinear(mixToMono(decoded), decoded.sampleRate, sampleRate)
    } finally {
        await context.close?.()
    }
}

export function floatToS16le(samples: Float32Array): Uint8Array {
    const output = new Uint8Array(samples.length * 2)
    const view = new DataView(output.buffer)
    for (let index = 0; index < samples.length; index++) {
        const value = Math.max(-32768, Math.min(32767, Math.round(samples[index] * 32767)))
        view.setInt16(index * 2, value, true)
    }
    return output
}

export function s16leToSamples(pcm: Uint8Array): number[] {
    const view = new DataView(pcm.buffer, pcm.byteOffset, pcm.byteLength)
    const count = Math.floor(pcm.byteLength / 2)
    const samples = new Array<number>(count)
    for (let index = 0; index < count; index++) samples[index] = view.getInt16(index * 2, true)
    return samples
}
