import type { RecognizedTrack } from './types.js'

export const STREAMING_PROVIDERS: Record<string, { name: string, url: string }> = {
    apple: {
        name: 'Apple Music',
        url: 'https://music.apple.com/search?term=$s'
    },
    deezer: {
        name: 'Deezer',
        url: 'https://www.deezer.com/search/$s'
    },
    spotify: {
        name: 'Spotify',
        url: 'https://open.spotify.com/search/$s'
    },
    youtube: {
        name: 'YouTube',
        url: 'https://www.youtube.com/results?search_query=$s'
    },
    youtube_music: {
        name: 'YouTube Music',
        url: 'https://music.youtube.com/search?q=$s'
    },
    kkbox: {
        name: 'KKBOX',
        url: 'https://www.kkbox.com/tw/tc/search.php?word=$s'
    },
    soundcloud: {
        name: 'SoundCloud',
        url: 'https://soundcloud.com/search?q=$s'
    },
    tidal: {
        name: 'Tidal',
        url: 'https://tidal.com/search?q=$s'
    },
    beatport: {
        name: 'Beatport',
        url: 'https://www.beatport.com/de/search?q=$s'
    },
    qq_music: {
        name: 'QQ Music',
        url: 'https://y.qq.com/n/ryqq/search?w=$s'
    },
    netease_music: {
        name: 'Netease Music',
        url: 'https://music.163.com/#/search/m/?s=$s'
    },
    google_search: {
        name: 'Google Search',
        url: 'https://www.google.com/search?q=$s'
    },
    duckduckgo_search: {
        name: 'DuckDuckGo Search',
        url: 'https://duckduckgo.com/?q=$s'
    },
    musicbrainz: {
        name: 'MusicBrainz',
        url: 'https://musicbrainz.org/search?query=$s&type=recording'
    },
    lrclib: {
        name: 'LRCLIB',
        url: 'https://lrclib.net/search/$s'
    }
}

const LINK_KEYS = Object.keys(STREAMING_PROVIDERS)

export function addStreamLinks(result: RecognizedTrack): RecognizedTrack {
    const query = encodeURIComponent(`${result.title} ${result.artist}`.trim())
    const links = result as RecognizedTrack & Record<string, string | undefined>
    for (const key of LINK_KEYS) {
        if (!links[key]) {
            links[key] = STREAMING_PROVIDERS[key].url.replace('$s', query)
        }
    }
    return result
}
