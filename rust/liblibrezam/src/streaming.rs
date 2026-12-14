use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};

use crate::types::RecognitionResult;

/// ASCII bytes `encodeURIComponent` percent-encodes. `-_.!~*'()` stay literal.
const ENCODE_URI_COMPONENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'$')
    .add(b'%')
    .add(b'&')
    .add(b'+')
    .add(b',')
    .add(b'/')
    .add(b':')
    .add(b';')
    .add(b'<')
    .add(b'=')
    .add(b'>')
    .add(b'?')
    .add(b'@')
    .add(b'[')
    .add(b'\\')
    .add(b']')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'|')
    .add(b'}');

pub struct StreamingProvider {
    pub key: &'static str,
    pub name: &'static str,
    pub url: &'static str,
}

pub const STREAMING_PROVIDERS: &[StreamingProvider] = &[
    StreamingProvider { key: "apple", name: "Apple Music", url: "https://music.apple.com/search?term=$s" },
    StreamingProvider { key: "deezer", name: "Deezer", url: "https://www.deezer.com/search/$s" },
    StreamingProvider { key: "spotify", name: "Spotify", url: "https://open.spotify.com/search/$s" },
    StreamingProvider { key: "youtube", name: "YouTube", url: "https://www.youtube.com/results?search_query=$s" },
    StreamingProvider { key: "youtube_music", name: "YouTube Music", url: "https://music.youtube.com/search?q=$s" },
    StreamingProvider { key: "kkbox", name: "KKBOX", url: "https://www.kkbox.com/tw/tc/search.php?word=$s" },
    StreamingProvider { key: "soundcloud", name: "SoundCloud", url: "https://soundcloud.com/search?q=$s" },
    StreamingProvider { key: "tidal", name: "Tidal", url: "https://tidal.com/search?q=$s" },
    StreamingProvider { key: "beatport", name: "Beatport", url: "https://www.beatport.com/de/search?q=$s" },
    StreamingProvider { key: "qq_music", name: "QQ Music", url: "https://y.qq.com/n/ryqq/search?w=$s" },
    StreamingProvider { key: "netease_music", name: "Netease Music", url: "https://music.163.com/#/search/m/?s=$s" },
    StreamingProvider { key: "google_search", name: "Google Search", url: "https://www.google.com/search?q=$s" },
    StreamingProvider { key: "duckduckgo_search", name: "DuckDuckGo Search", url: "https://duckduckgo.com/?q=$s" },
    StreamingProvider { key: "musicbrainz", name: "MusicBrainz", url: "https://musicbrainz.org/search?query=$s&type=recording" },
    StreamingProvider { key: "lrclib", name: "LRCLIB", url: "https://lrclib.net/search/$s" },
];

pub(crate) fn encode_uri_component(value: &str) -> String {
    utf8_percent_encode(value, ENCODE_URI_COMPONENT).to_string()
}

fn fill(slot: &mut Option<String>, template: &str, query: &str) {
    if slot.as_ref().map(|value| value.is_empty()).unwrap_or(true) {
        *slot = Some(template.replace("$s", query));
    }
}

pub(crate) fn add_stream_links(result: &mut RecognitionResult) {
    let query = encode_uri_component(format!("{} {}", result.title, result.artist).trim());
    for provider in STREAMING_PROVIDERS {
        let slot = match provider.key {
            "apple" => &mut result.apple,
            "deezer" => &mut result.deezer,
            "spotify" => &mut result.spotify,
            "youtube" => &mut result.youtube,
            "youtube_music" => &mut result.youtube_music,
            "kkbox" => &mut result.kkbox,
            "soundcloud" => &mut result.soundcloud,
            "tidal" => &mut result.tidal,
            "beatport" => &mut result.beatport,
            "qq_music" => &mut result.qq_music,
            "netease_music" => &mut result.netease_music,
            "google_search" => &mut result.google_search,
            "duckduckgo_search" => &mut result.duckduckgo_search,
            "musicbrainz" => &mut result.musicbrainz,
            "lrclib" => &mut result.lrclib,
            _ => continue,
        };
        fill(slot, provider.url, &query);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_component_matches_javascript() {
        assert_eq!(encode_uri_component("あ a"), "%E3%81%82%20a");
        assert_eq!(encode_uri_component("hello-world_~!*()'"), "hello-world_~!*()'");
    }
}
