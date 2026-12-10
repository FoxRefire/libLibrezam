import { ownedBytes } from '../audio.js'
import { encodeBase64 } from '../base64.js'
import { RecognitionError } from '../errors.js'
import { readJson, requestInit } from '../http.js'
import { resolveMode } from '../modes.js'
import type { RecognizeOptions, RecognizedTrack } from '../types.js'

function identifyUrl(host: string): string {
    const trimmed = host.trim().replace(/\/+$/, '')
    if (/^https?:\/\//i.test(trimmed)) return `${trimmed}/v1/identify`
    return `https://${trimmed}/v1/identify`
}

async function createSignature(accessKey: string, accessSecret: string, timestamp: number): Promise<string> {
    const payload = ['POST', '/v1/identify', accessKey, 'audio', '1', timestamp].join('\n')
    const key = await crypto.subtle.importKey(
        'raw',
        new TextEncoder().encode(accessSecret),
        { name: 'HMAC', hash: 'SHA-1' },
        false,
        ['sign']
    )
    const signature = await crypto.subtle.sign('HMAC', key, new TextEncoder().encode(payload))
    return encodeBase64(new Uint8Array(signature))
}

interface AcrMetadata {
    title?: string
    artists?: { name?: string }[]
    album?: { name?: string }
    external_metadata?: {
        deezer?: { track?: { id?: string } }
        spotify?: { track?: { id?: string } }
        youtube?: { vid?: string }
    }
}

export async function recognizeAcr(bytes: Uint8Array, options: RecognizeOptions, fetchImpl: typeof fetch): Promise<RecognizedTrack> {
    const acr = options.acr
    const host = acr?.host?.trim()
    const accessKey = acr?.accessKey?.trim()
    const accessSecret = acr?.accessSecret?.trim()
    if (!host || !accessKey || !accessSecret) {
        throw new RecognitionError('acr', 'ACRCloud requires options.acr.host, options.acr.accessKey, and options.acr.accessSecret. This library does not include default ACR credentials.')
    }
    const mode = resolveMode(acr?.mode, 'acr')
    const timestamp = Date.now() / 1000
    const body = new FormData()
    body.append('access_key', accessKey)
    body.append('data_type', 'audio')
    body.append('signature_version', '1')
    body.append('signature', await createSignature(accessKey, accessSecret, timestamp))
    body.append('timestamp', String(timestamp))
    body.append('sample', new Blob([ownedBytes(bytes)]), 'sample')
    body.append('sample_bytes', String(bytes.byteLength))

    const response = await fetchImpl(identifyUrl(host), requestInit({ method: 'POST', body }, options.signal))
    const payload = await readJson(response, 'acr') as {
        status?: { msg?: string, code?: number }
        metadata?: { music?: AcrMetadata[], humming?: AcrMetadata[] }
    }
    const music = payload.metadata?.music?.[0]
    const humming = payload.metadata?.humming?.[0]
    const metadata = mode === 'original' ? music : mode === 'humming' ? humming : (music ?? humming)
    if (!metadata?.title) {
        throw new RecognitionError('acr', payload.status?.msg || 'ACRCloud recognition found no match')
    }

    const track: RecognizedTrack = {
        title: metadata.title,
        artist: metadata.artists?.[0]?.name ?? '',
        album: metadata.album?.name ?? '',
        art: '',
        raw: options.includeRaw ? payload : undefined
    }
    const deezerId = metadata.external_metadata?.deezer?.track?.id
    const spotifyId = metadata.external_metadata?.spotify?.track?.id
    const youtubeId = metadata.external_metadata?.youtube?.vid
    if (deezerId) track.deezer = `https://www.deezer.com/track/${deezerId}`
    if (spotifyId) track.spotify = `https://open.spotify.com/track/${spotifyId}`
    if (youtubeId) track.youtube = `https://www.youtube.com/watch?v=${youtubeId}`
    return track
}
