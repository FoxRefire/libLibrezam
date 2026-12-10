#ifndef LIBLIBREZAM_H
#define LIBLIBREZAM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Recognize music in audio file bytes.
 *
 * audio / audio_len: file bytes (WAV, MP3, FLAC, Ogg, AAC, and the other
 * formats accepted by the Rust API). audio may be NULL only when audio_len is 0.
 * backend: "shazam", "audd", "acr", "tencent", "netease", or "kugou"
 *          (aliases "acrcloud", "qq", "qqmusic", "ncm", and "kg" are accepted).
 * options_json: UTF-8 JSON object, or NULL for defaults. Example:
 *   {"streaming_links":true,"shazam":{"language":"ja","country":"JP","timezone":"Asia/Tokyo"},
 *    "audd":{"api_token":"..."},
 *    "acr":{"host":"...","access_key":"...","access_secret":"...","mode":"both"},
 *    "tencent":{"mode":"both"},
 *    "netease":{"proxy_url":"https://example.test/fingerprint"},
 *    "kugou":{"app_id":100}}
 * mode is "original", "humming", or "both".
 *
 * On success (return 0), *out_json is a newly allocated UTF-8 JSON object with
 * title, artist, album, art, backend, and streaming links.
 * On failure, *out_error is set when out_error is non-NULL.
 * Free both strings with liblibrezam_string_free. Passing a slot as NULL
 * discards that string; out_json itself must be non-NULL.
 *
 * Returns 0 on success, -1 on invalid input, -2 on a recognition error,
 * and -3 if the library panicked.
 *
 * Shazam fingerprinting of in-memory audio writes a temporary file.
 * On Android, set TMPDIR to the app cache directory before calling.
 * AAudio (pulled in by the Shazam fingerprinter) needs Android API 26+.
 */
int32_t liblibrezam_recognize(
    const uint8_t *audio,
    size_t audio_len,
    const char *backend,
    const char *options_json,
    char **out_json,
    char **out_error);

void liblibrezam_string_free(char *ptr);

#ifdef __cplusplus
}
#endif

#endif /* LIBLIBREZAM_H */
