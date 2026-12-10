import { decodeMono, floatToS16le, ownedBytes } from '../audio.js'
import { RecognitionError } from '../errors.js'
import { readJson, requestInit } from '../http.js'
import type { RecognizeOptions, RecognizedTrack } from '../types.js'

const ANDROID_KEY = 'OIlwieks28dk2k092lksi2UIkp'
const DEFAULT_ENDPOINT = 'https://gateway.kugou.com/fingerprint.service/v1/music_trackid_mulit'
const DEFAULT_APP_ID = 1005
const DEFAULT_CLIENT_VERSION = 20489

interface KugouAuthor {
    name?: string
    author_name?: string
}

interface KugouItem {
    songname?: string
    song_name?: string
    songNameSuffix?: string
    song_name_suffix?: string
    singername?: string
    singer_name?: string
    authors?: KugouAuthor[]
    album?: unknown
    album_name?: string
    union_cover?: string
}

function resample16kTo8k(pcm: Uint8Array): Uint8Array {
    const outSamples = Math.floor(pcm.length / 4)
    const output = new Uint8Array(outSamples * 2)
    const source = new DataView(pcm.buffer, pcm.byteOffset, pcm.byteLength)
    const destination = new DataView(output.buffer)
    for (let index = 0; index < outSamples; index++) {
        const first = source.getInt16(index * 4, true)
        const second = index * 4 + 2 < pcm.length ? source.getInt16(index * 4 + 2, true) : first
        destination.setInt16(index * 2, Math.max(-32768, Math.min(32767, Math.round((first + second) / 2))), true)
    }
    return output
}

function md5(data: Uint8Array | string): string {
    const bytes = typeof data === 'string' ? new TextEncoder().encode(data) : data
    const bitLength = bytes.length * 8
    const padZeros = ((56 - ((bytes.length + 1) % 64)) + 64) % 64
    const total = bytes.length + 1 + padZeros + 8
    const buffer = new Uint8Array(total)
    buffer.set(bytes)
    buffer[bytes.length] = 0x80
    const view = new DataView(buffer.buffer)
    view.setUint32(total - 8, bitLength >>> 0, true)
    view.setUint32(total - 4, Math.floor(bitLength / 0x100000000), true)

    let a0 = 0x67452301
    let b0 = 0xefcdab89
    let c0 = 0x98badcfe
    let d0 = 0x10325476
    const shifts = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21
    ]
    const constants = new Uint32Array(64)
    for (let index = 0; index < 64; index++) constants[index] = Math.floor(Math.abs(Math.sin(index + 1)) * 0x100000000)
    const rotate = (value: number, amount: number) => (((value << amount) | (value >>> (32 - amount))) >>> 0)

    for (let offset = 0; offset < total; offset += 64) {
        let a = a0
        let b = b0
        let c = c0
        let d = d0
        for (let index = 0; index < 64; index++) {
            let mixed: number
            let sourceWord: number
            if (index < 16) {
                mixed = (b & c) | (~b & d)
                sourceWord = index
            } else if (index < 32) {
                mixed = (d & b) | (~d & c)
                sourceWord = (5 * index + 1) % 16
            } else if (index < 48) {
                mixed = b ^ c ^ d
                sourceWord = (3 * index + 5) % 16
            } else {
                mixed = c ^ (b | ~d)
                sourceWord = (7 * index) % 16
            }
            mixed = (mixed + a + constants[index] + view.getUint32(offset + sourceWord * 4, true)) >>> 0
            a = d
            d = c
            c = b
            b = (b + rotate(mixed, shifts[index])) >>> 0
        }
        a0 = (a0 + a) >>> 0
        b0 = (b0 + b) >>> 0
        c0 = (c0 + c) >>> 0
        d0 = (d0 + d) >>> 0
    }

    const digest = new DataView(new ArrayBuffer(16))
    digest.setUint32(0, a0, true)
    digest.setUint32(4, b0, true)
    digest.setUint32(8, c0, true)
    digest.setUint32(12, d0, true)
    return [...new Uint8Array(digest.buffer)].map(byte => byte.toString(16).padStart(2, '0')).join('')
}

function deviceIdentity() {
    const dfid = '-'
    const mid = BigInt(`0x${md5(dfid)}`).toString()
    return { dfid, mid, uuid: md5(`${dfid}${mid}`) }
}

function signRequest(params: Record<string, string | number>, body: Uint8Array): string {
    const paramsString = Object.keys(params).sort().map(name => `${name}=${String(params[name])}`).join('')
    const key = new TextEncoder().encode(ANDROID_KEY)
    const paramsBytes = new TextEncoder().encode(paramsString)
    const data = new Uint8Array(key.length + paramsBytes.length + body.length + key.length)
    let offset = 0
    data.set(key, offset); offset += key.length
    data.set(paramsBytes, offset); offset += paramsBytes.length
    data.set(body, offset); offset += body.length
    data.set(key, offset)
    return md5(data)
}

function albumName(item: KugouItem): string {
    const album = Array.isArray(item.album) ? item.album[0] : item.album
    if (typeof album === 'string') return album
    if (album && typeof album === 'object') {
        const record = album as { albumname?: string, album_name?: string, name?: string }
        return record.albumname ?? record.album_name ?? record.name ?? item.album_name ?? ''
    }
    return item.album_name ?? ''
}

function mapItem(item: KugouItem): RecognizedTrack | undefined {
    const baseName = item.songname ?? item.song_name ?? ''
    if (!baseName) return undefined
    const suffix = item.songNameSuffix ?? item.song_name_suffix
    const authors = Array.isArray(item.authors) ? item.authors : []
    return {
        title: suffix ? `${baseName} (${suffix})` : baseName,
        artist: item.singername ?? item.singer_name ?? authors.map(author => author.name ?? author.author_name).filter(Boolean).join('、'),
        album: albumName(item),
        art: item.union_cover ? item.union_cover.replace('{size}', '400') : ''
    }
}

function itemsOf(response: { data?: unknown }): KugouItem[] {
    if (Array.isArray(response.data)) return response.data as KugouItem[]
    if (response.data && typeof response.data === 'object') {
        const record = response.data as { list?: unknown, songs?: unknown }
        if (Array.isArray(record.list)) return record.list as KugouItem[]
        if (Array.isArray(record.songs)) return record.songs as KugouItem[]
    }
    return []
}

export async function recognizeKugou(bytes: Uint8Array, options: RecognizeOptions, fetchImpl: typeof fetch): Promise<RecognizedTrack> {
    const pcm = resample16kTo8k(floatToS16le(await decodeMono(bytes, 16000, 'kugou')))
    if (!pcm.length) throw new RecognitionError('kugou', 'Kugou recognition found no match')

    const clienttime = Math.floor(Date.now() / 1000)
    const device = deviceIdentity()
    const params = {
        ...device,
        appid: options.kugou?.appId ?? DEFAULT_APP_ID,
        clientver: options.kugou?.clientVersion ?? DEFAULT_CLIENT_VERSION,
        clienttime,
        fpid: Date.now(),
        area_code: 1,
        include_unpublish: 1,
        useid: 0,
        multi_result: 1
    }
    const query = new URLSearchParams({
        ...Object.fromEntries(Object.entries(params).map(([name, value]) => [name, String(value)])),
        signature: signRequest(params, pcm)
    })
    const endpoint = options.kugou?.endpoint?.trim() || DEFAULT_ENDPOINT
    const response = await fetchImpl(`${endpoint}?${query.toString()}`, requestInit({
        method: 'POST',
        headers: {
            'content-type': 'application/octet-stream',
            dfid: '-',
            mid: device.mid,
            clienttime: String(clienttime),
            'kg-rc': '1',
            'kg-thash': '5d816a0',
            'kg-rec': '1',
            'kg-rf': 'B9EDA08A64250DEFFBCADDEE00F8F25F'
        },
        body: ownedBytes(pcm)
    }, options.signal))
    if (!response.ok) throw new RecognitionError('kugou', `Kugou recognition failed (${response.status})`)
    const payload = await readJson(response, 'kugou') as { status?: number, error_msg?: string, msg?: string, data?: unknown }
    const song = itemsOf(payload).map(mapItem).find(Boolean)
    if (payload.status !== 1 || !song) {
        throw new RecognitionError('kugou', payload.error_msg || payload.msg || 'Kugou recognition found no match')
    }
    return {
        ...song,
        raw: options.includeRaw ? payload : undefined
    }
}
