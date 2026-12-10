import assert from 'node:assert/strict'
import { describe, it } from 'node:test'
import { createNeteaseFingerprint, recognize } from '../src/index.ts'
import { makeWav } from '../../liblibrezam/test/wav.ts'

function sine(sampleRate: number, seconds: number): Float32Array {
    const length = Math.floor(sampleRate * seconds)
    const samples = new Float32Array(length)
    for (let index = 0; index < length; index++) {
        samples[index] = Math.sin((2 * Math.PI * 440 * index) / sampleRate) * 0.4
    }
    return samples
}

describe('local Netease fingerprint', () => {
    it('creates a fingerprint without a proxy', { timeout: 30_000 }, async () => {
        const fingerprint = await createNeteaseFingerprint({
            samples: sine(48000, 6),
            sampleRate: 48000,
            duration: 6
        })
        assert.equal(typeof fingerprint, 'string')
        assert.ok(fingerprint.length > 64)
    })

    it('recognizes through the local encoder and the public match API', { timeout: 30_000 }, async () => {
        const urls: string[] = []
        const result = await recognize(makeWav(440, 1, 44100), 'netease', {
            streamingLinks: false,
            fetch: async (input, init) => {
                urls.push(String(input))
                const body = init?.body instanceof URLSearchParams ? init.body.toString() : ''
                assert.match(body, /rawdata=/)
                assert.doesNotMatch(body, /rawdata=$/)
                return new Response(JSON.stringify({
                    data: { result: [{ song: { name: 'Local Song', artists: [{ name: 'Local Artist' }], album: { name: 'Local Album', picUrl: '' } } }] }
                }), { headers: { 'content-type': 'application/json' } })
            }
        })
        assert.deepEqual(urls.map(url => new URL(url).host), ['interface.music.163.com'])
        assert.equal(result.title, 'Local Song')
        assert.equal(result.backend, 'netease')
    })
})
