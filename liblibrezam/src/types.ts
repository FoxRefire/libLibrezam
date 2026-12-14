export const BACKENDS = ['shazam', 'audd', 'acr', 'tencent', 'netease', 'kugou'] as const

export type BackendName = typeof BACKENDS[number]

/** PCM, a compressed audio file, or a filesystem path to one. Node.js `Buffer` is a `Uint8Array`. */
export type AudioInput = string | Blob | Uint8Array | ArrayBuffer

/** `original` queries the recorded-audio index, `humming` queries the hummed-audio index, and `both` prefers a recorded-audio match. */
export type MatchMode = 'original' | 'humming' | 'both'

export interface ShazamOptions {
    /**
     * Language of the returned metadata. A tag such as `ja` or `ja-JP` is accepted.
     * When a region is included and `country` is omitted, that region is used too.
     * Default language is `en`.
     */
    language?: string
    /** Storefront country used in the Shazam request. Default `US`, unless `language` includes a region. */
    country?: string
    /** IANA timezone sent with the recognition request. Default `Europe/Paris`. */
    timezone?: string
}

export interface AuddOptions {
    /** AudD API token. Required. This library does not supply one. */
    apiToken: string
    /** Recognition endpoint. Default `https://api.audd.io/`. */
    endpoint?: string
    /** Comma-separated extra services to return. Default `apple_music,spotify,deezer`. */
    return?: string
}

export interface AcrOptions {
    /** ACRCloud identify host, with or without a scheme. Example: `identify-eu-west-1.acrcloud.com`. */
    host: string
    accessKey: string
    accessSecret: string
    /** Default `both`. */
    mode?: MatchMode
}

export interface TencentOptions {
    /** Default `both`. Original audio uses `fpType=5`. Humming uses `fpType=4`. */
    mode?: MatchMode
    /** Default `https://c6.y.qq.com/youtu/humming/search`. */
    endpoint?: string
}

/** Mono 48 kHz PCM handed to a local Netease fingerprint encoder. */
export interface NeteaseFingerprintAudio {
    samples: Float32Array
    sampleRate: 48000
    /** Seconds of audio the encoder should cover. Default 6. */
    duration: number
}

export interface NeteaseOptions {
    /**
     * Preprocessing proxy for the free build. The proxy receives little-endian
     * float32 mono PCM at 48 kHz and returns a fingerprint, or a finished
     * recognition payload from an existing full proxy.
     */
    proxyUrl?: string
    /**
     * Local fingerprint encoder. `liblibrezam-nonfree` installs this so the
     * proprietary blob never has to live in the free package.
     */
    encode?: (audio: NeteaseFingerprintAudio) => Promise<string>
    /** Seconds of audio encoded into the fingerprint. Default 6. */
    duration?: number
    sessionId?: string
    /** Default `shazam_v2`. */
    algorithmCode?: string
    /** Default `2`. */
    times?: number
    /** Default `1`. */
    decrypt?: string
}

export interface KugouOptions {
    /** Default `https://gateway.kugou.com/fingerprint.service/v1/music_trackid_mulit`. */
    endpoint?: string
    /** Default `1005`. */
    appId?: number
    /** Default `20489`. */
    clientVersion?: number
}

export interface RecognizeOptions {
    /** When false, search links are not added for empty providers. Direct links from the API are kept. Default true. */
    streamingLinks?: boolean
    /** Attach the provider payload as `raw`. Default false. */
    includeRaw?: boolean
    /** Override the HTTP client. Defaults to global `fetch`. */
    fetch?: typeof fetch
    signal?: AbortSignal
    shazam?: ShazamOptions
    audd?: AuddOptions
    acr?: AcrOptions
    tencent?: TencentOptions
    netease?: NeteaseOptions
    kugou?: KugouOptions
}

export interface RecognitionResult {
    title: string
    artist: string
    album: string
    art: string
    backend: BackendName
    raw?: unknown
    apple?: string
    deezer?: string
    spotify?: string
    youtube?: string
    youtube_music?: string
    kkbox?: string
    soundcloud?: string
    tidal?: string
    beatport?: string
    qq_music?: string
    netease_music?: string
    google_search?: string
    duckduckgo_search?: string
    musicbrainz?: string
    lrclib?: string
}

export type RecognizedTrack = Omit<RecognitionResult, 'backend'>
