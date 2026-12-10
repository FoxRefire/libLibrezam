import { ownedBytes } from '../audio.js'
import { RecognitionError } from '../errors.js'
import { readJson, requestInit } from '../http.js'
import type { RecognizeOptions, RecognizedTrack } from '../types.js'

export async function recognizeAudd(bytes: Uint8Array, options: RecognizeOptions, fetchImpl: typeof fetch): Promise<RecognizedTrack> {
    const token = options.audd?.apiToken?.trim()
    if (!token) throw new RecognitionError('audd', 'AudD requires options.audd.apiToken')

    const endpoint = options.audd?.endpoint?.trim() || 'https://api.audd.io/'
    const body = new FormData()
    body.append('api_token', token)
    body.append('file', new Blob([ownedBytes(bytes)]), 'audio')
    body.append('return', options.audd?.return?.trim() || 'apple_music,spotify,deezer')

    const response = await fetchImpl(endpoint, requestInit({ method: 'POST', body }, options.signal))
    const payload = await readJson(response, 'audd') as {
        status?: string
        error?: { error_message?: string }
        result?: {
            title?: string
            artist?: string
            album?: string
            song_link?: string
            apple_music?: { url?: string }
            deezer?: { link?: string }
            spotify?: { external_urls?: { spotify?: string } }
        } | null
    }
    if (payload.status === 'error') {
        throw new RecognitionError('audd', payload.error?.error_message || 'AudD recognition failed')
    }
    const result = payload.result
    if (!result?.title) throw new RecognitionError('audd', 'AudD recognition found no match')

    return {
        title: result.title,
        artist: result.artist ?? '',
        album: result.album ?? '',
        art: result.song_link ? `${result.song_link}?thumb` : '',
        apple: result.apple_music?.url,
        deezer: result.deezer?.link,
        spotify: result.spotify?.external_urls?.spotify,
        raw: options.includeRaw ? payload : undefined
    }
}
