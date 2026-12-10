import { createRequire } from 'node:module'
import { decodeMono, floatToS16le, s16leToSamples } from '../audio.js'
import { RecognitionError } from '../errors.js'
import { readJson, requestInit } from '../http.js'
import type { RecognizeOptions, RecognizedTrack } from '../types.js'

const require = createRequire(import.meta.url)

interface ShazamSignature {
    encodeToUri(): string
    numberSamples: number
    sampleRateHz: number
}

interface SignatureGenerator {
    getSignature(samples: number[]): ShazamSignature | null
}

let Generator: (new () => SignatureGenerator) | undefined

function signatureGenerator(): SignatureGenerator {
    if (!Generator) {
        let exported: { SignatureGenerator?: new () => SignatureGenerator }
        try {
            exported = require('shazam-api/dist/algorithm.js')
        } catch (error) {
            throw new RecognitionError('shazam', 'The Shazam signature builder is not built. From liblibrezam, run npm run build:shazam.', { cause: error })
        }
        if (!exported.SignatureGenerator) {
            throw new RecognitionError('shazam', 'shazam-api did not export SignatureGenerator')
        }
        Generator = exported.SignatureGenerator
    }
    return new Generator()
}

function uuid(): string {
    return 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, character => {
        const random = Math.random() * 16 | 0
        const value = character === 'x' ? random : (random & 0x3) | 0x8
        return value.toString(16)
    }).toUpperCase()
}

export function resolveShazamLocale(options: RecognizeOptions['shazam']): { language: string, country: string } {
    let language = options?.language?.trim() || 'en'
    let country = options?.country?.trim() || ''
    const parts = language.split(/[-_]/)
    if (parts.length > 1) {
        language = parts[0]
        if (!country && parts[1]) country = parts[1]
    }
    if (!/^[a-z]{2,8}$/i.test(language)) {
        throw new RecognitionError('shazam', `Invalid Shazam language "${options?.language ?? ''}"`)
    }
    country = country || 'US'
    if (!/^[a-z]{2}$/i.test(country)) {
        throw new RecognitionError('shazam', `Invalid Shazam country "${options?.country ?? country}"`)
    }
    return { language: language.toLowerCase(), country: country.toUpperCase() }
}

function assignProviderLink(links: Partial<RecognizedTrack>, label: string, uri: string | undefined) {
    if (!uri || !uri.startsWith('http')) return
    const name = label.toUpperCase()
    if (name.includes('APPLE')) links.apple ??= uri
    else if (name.includes('SPOTIFY')) links.spotify ??= uri
    else if (name.includes('DEEZER')) links.deezer ??= uri
    else if (name.includes('YOUTUBE')) links.youtube ??= uri
}

function linksFromTrack(track: Record<string, any>): Partial<RecognizedTrack> {
    const links: Partial<RecognizedTrack> = {}
    const providers = track.hub?.providers ?? []
    for (const provider of providers) {
        const uri = provider.actions?.find((action: { uri?: string }) => action.uri)?.uri
        assignProviderLink(links, String(provider.type ?? provider.caption ?? ''), uri)
    }
    for (const option of track.hub?.options ?? []) {
        const uri = option.actions?.find((action: { uri?: string }) => action.uri)?.uri
        assignProviderLink(links, String(option.providername ?? option.type ?? ''), uri)
    }
    const youtube = track.sections?.find((section: { youtubeurl?: string }) => section.youtubeurl)?.youtubeurl
    if (youtube) links.youtube ??= youtube
    return links
}

function albumOf(track: Record<string, any>): string {
    const section = track.sections?.find((item: { type?: string }) => item.type === 'SONG') ?? track.sections?.[0]
    return section?.metadata?.find((item: { title?: string, text?: string }) => item.title === 'Album')?.text
        ?? section?.metadata?.[0]?.text
        ?? ''
}

export async function recognizeShazam(bytes: Uint8Array, options: RecognizeOptions, fetchImpl: typeof fetch): Promise<RecognizedTrack> {
    const locale = resolveShazamLocale(options.shazam)
    const pcm = floatToS16le(await decodeMono(bytes, 16000, 'shazam'))
    const signature = signatureGenerator().getSignature(s16leToSamples(pcm))
    if (!signature) throw new RecognitionError('shazam', 'Failed to generate a Shazam signature')

    const url = new URL(`https://amp.shazam.com/discovery/v5/${locale.language}/${locale.country}/iphone/-/tag/${uuid()}/${uuid()}`)
    for (const [key, value] of Object.entries({
        sync: 'true',
        webv3: 'true',
        sampling: 'true',
        connected: '',
        shazamapiversion: 'v3',
        sharehub: 'true',
        hubv5minorversion: 'v5.1',
        hidelb: 'true',
        video: 'v3'
    })) url.searchParams.append(key, value)

    const body = {
        timezone: options.shazam?.timezone ?? 'Europe/Paris',
        signature: {
            uri: signature.encodeToUri(),
            samplems: Math.round(signature.numberSamples / signature.sampleRateHz * 1000)
        },
        timestamp: Date.now(),
        context: {},
        geolocation: {}
    }
    const response = await fetchImpl(url, requestInit({
        method: 'POST',
        headers: {
            'X-Shazam-Platform': 'IPHONE',
            'X-Shazam-AppVersion': '14.1.0',
            Accept: '*/*',
            'Content-Type': 'application/json',
            'Accept-Language': locale.language,
            'User-Agent': 'Shazam/3685 CFNetwork/1197 Darwin/20.0.0'
        },
        body: JSON.stringify(body)
    }, options.signal))
    const payload = await readJson(response, 'shazam') as {
        matches?: unknown[]
        track?: Record<string, any>
    }
    if (!payload.matches?.length || !payload.track?.title) {
        throw new RecognitionError('shazam', 'Shazam recognition found no match')
    }
    const track = payload.track
    return {
        title: track.title,
        artist: track.subtitle ?? '',
        album: albumOf(track),
        art: track.share?.image ?? track.images?.coverart ?? '',
        ...linksFromTrack(track),
        raw: options.includeRaw ? payload : undefined
    }
}
