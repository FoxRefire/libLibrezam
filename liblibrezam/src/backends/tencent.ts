import { decodeMono, floatToS16le } from '../audio.js'
import { decodeBase64, encodeBase64 } from '../base64.js'
import { RecognitionError } from '../errors.js'
import { readJson, requestInit } from '../http.js'
import { resolveMode } from '../modes.js'
import type { RecognizeOptions, RecognizedTrack } from '../types.js'

const DEFAULT_ENDPOINT = 'https://c6.y.qq.com/youtu/humming/search'

interface TencentSong {
    songname?: string
    singername?: string
    albumname?: string
    albummid?: string
}

interface TencentResponse {
    message?: string
    songlist?: TencentSong[]
}

function decodeText(value: string | undefined): string {
    if (!value) return ''
    try {
        return new TextDecoder().decode(decodeBase64(value))
    } catch {
        return value
    }
}

function matched(response: TencentResponse): boolean {
    return Boolean(response.songlist?.length && response.songlist[0]?.songname)
}

async function makeRequest(pcm: Uint8Array, sessionId: number, fpType: number, endpoint: string, fetchImpl: typeof fetch, signal?: AbortSignal): Promise<TencentResponse> {
    const url = new URL(endpoint)
    url.searchParams.set('sessionid', String(sessionId))
    url.searchParams.set('recognizetype', '1')
    url.searchParams.set('fpType', String(fpType))
    const response = await fetchImpl(url, requestInit({
        method: 'POST',
        body: encodeBase64(pcm)
    }, signal))
    return await readJson(response, 'tencent') as TencentResponse
}

export async function recognizeTencent(bytes: Uint8Array, options: RecognizeOptions, fetchImpl: typeof fetch): Promise<RecognizedTrack> {
    const mode = resolveMode(options.tencent?.mode, 'tencent')
    const endpoint = options.tencent?.endpoint?.trim() || DEFAULT_ENDPOINT
    const pcm = floatToS16le(await decodeMono(bytes, 8000, 'tencent'))
    const sessionId = Date.now()

    let response: TencentResponse
    if (mode === 'humming') {
        response = await makeRequest(pcm, sessionId, 4, endpoint, fetchImpl, options.signal)
    } else if (mode === 'original') {
        response = await makeRequest(pcm, sessionId, 5, endpoint, fetchImpl, options.signal)
    } else {
        response = await makeRequest(pcm, sessionId, 5, endpoint, fetchImpl, options.signal)
        if (response.message === 'not_match') {
            response = await makeRequest(pcm, sessionId, 4, endpoint, fetchImpl, options.signal)
        }
    }

    const song = response.songlist?.[0]
    if (!matched(response) || !song) {
        throw new RecognitionError('tencent', 'Tencent recognition found no match')
    }
    return {
        title: decodeText(song.songname),
        artist: decodeText(song.singername),
        album: decodeText(song.albumname),
        art: song.albummid ? `https://y.gtimg.cn/music/photo_new/T002R300x300M000${song.albummid}.jpg` : '',
        raw: options.includeRaw ? response : undefined
    }
}
