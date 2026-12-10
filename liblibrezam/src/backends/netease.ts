import { decodeMono, ownedBytes } from '../audio.js'
import { RecognitionError } from '../errors.js'
import { readJson, requestInit } from '../http.js'
import type { NeteaseOptions, RecognizeOptions, RecognizedTrack } from '../types.js'

const MATCH_URL = 'https://interface.music.163.com/api/music/audio/match'

interface NeteaseSong {
    id?: number | string
    name?: string
    artists?: { name?: string }[]
    album?: { name?: string, picUrl?: string }
}

export function assertNeteaseOptions(options: RecognizeOptions) {
    const netease = options.netease
    if (typeof netease?.encode === 'function') return
    const proxyUrl = netease?.proxyUrl?.trim()
    if (!proxyUrl) {
        throw new RecognitionError('netease', 'Netease fingerprinting requires options.netease.proxyUrl on the free build, or a local encoder from liblibrezam-nonfree.')
    }
    let parsed: URL
    try {
        parsed = new URL(proxyUrl)
    } catch {
        throw new RecognitionError('netease', 'options.netease.proxyUrl must be an absolute URL')
    }
    if (parsed.protocol !== 'https:' && parsed.protocol !== 'http:') {
        throw new RecognitionError('netease', 'options.netease.proxyUrl must be an http(s) URL')
    }
}

function mapSong(result: unknown, raw: unknown, includeRaw: boolean | undefined): RecognizedTrack {
    const list = Array.isArray(result) ? result : []
    const song = (list[0] as { song?: NeteaseSong } | undefined)?.song
    if (!song?.name) throw new RecognitionError('netease', 'Netease recognition found no match')
    return {
        title: song.name,
        artist: song.artists?.[0]?.name ?? '',
        album: song.album?.name ?? '',
        art: song.album?.picUrl ?? '',
        raw: includeRaw ? raw : undefined
    }
}

async function matchFingerprint(fingerprint: string, netease: NeteaseOptions, fetchImpl: typeof fetch, signal?: AbortSignal): Promise<unknown> {
    const body = new URLSearchParams({
        sessionId: netease.sessionId ?? crypto.randomUUID(),
        algorithmCode: netease.algorithmCode ?? 'shazam_v2',
        duration: String(netease.duration ?? 6),
        rawdata: fingerprint,
        times: String(netease.times ?? 2),
        decrypt: netease.decrypt ?? '1'
    })
    const response = await fetchImpl(MATCH_URL, requestInit({
        method: 'POST',
        headers: {
            accept: '*/*',
            'accept-language': 'en-US,en;q=0.9,zh-CN;q=0.8,zh;q=0.7',
            'content-type': 'application/x-www-form-urlencoded; charset=UTF-8',
            origin: 'chrome-extension://pgphbbekcgpfaekhcbjamjjkegcclhhd',
            'user-agent': 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/102.0.0.0 Safari/537.36'
        },
        body
    }, signal))
    const payload = await readJson(response, 'netease') as { data?: { result?: unknown } }
    return payload.data?.result
}

function fingerprintFromProxy(payload: unknown): string | undefined {
    if (typeof payload === 'string' && payload.trim()) return payload.trim()
    if (!payload || typeof payload !== 'object' || Array.isArray(payload)) return undefined
    const record = payload as Record<string, unknown>
    for (const key of ['fingerprint', 'rawdata', 'encoded']) {
        if (typeof record[key] === 'string' && record[key].trim()) return record[key].trim()
    }
    return undefined
}

function resultFromProxy(payload: unknown): unknown | undefined {
    if (Array.isArray(payload)) return payload
    if (!payload || typeof payload !== 'object') return undefined
    const record = payload as { data?: { result?: unknown }, result?: unknown }
    if (record.data && 'result' in record.data) return record.data.result
    if (Array.isArray(record.result)) return record.result
    return undefined
}

export async function recognizeNetease(bytes: Uint8Array, options: RecognizeOptions, fetchImpl: typeof fetch): Promise<RecognizedTrack> {
    assertNeteaseOptions(options)
    const netease = options.netease ?? {}
    const duration = netease.duration ?? 6
    const samples = await decodeMono(bytes, 48000, 'netease')

    if (netease.encode) {
        const fingerprint = (await netease.encode({ samples, sampleRate: 48000, duration })).trim()
        if (!fingerprint) throw new RecognitionError('netease', 'Netease fingerprint encoder returned an empty fingerprint')
        const result = await matchFingerprint(fingerprint, netease, fetchImpl, options.signal)
        return mapSong(result, result, options.includeRaw)
    }

    const response = await fetchImpl(netease.proxyUrl!.trim(), requestInit({
        method: 'POST',
        headers: { 'content-type': 'application/octet-stream' },
        body: ownedBytes(new Uint8Array(samples.buffer, samples.byteOffset, samples.byteLength))
    }, options.signal))
    if (!response.ok) {
        throw new RecognitionError('netease', `Netease proxy failed (${response.status})`)
    }
    const text = (await response.text()).trim()
    if (!text) throw new RecognitionError('netease', 'Netease proxy returned an empty body')

    let payload: unknown = text
    if (text.startsWith('{') || text.startsWith('[') || text.startsWith('"')) {
        try {
            payload = JSON.parse(text)
        } catch (error) {
            throw new RecognitionError('netease', 'Netease proxy returned invalid JSON', { cause: error })
        }
    }

    const fingerprint = fingerprintFromProxy(payload)
    if (fingerprint && !Array.isArray(payload)) {
        const result = await matchFingerprint(fingerprint, netease, fetchImpl, options.signal)
        return mapSong(result, result, options.includeRaw)
    }
    const result = resultFromProxy(payload)
    if (result !== undefined) return mapSong(result, payload, options.includeRaw)
    throw new RecognitionError('netease', 'Netease proxy response was not a fingerprint or a recognition result')
}
