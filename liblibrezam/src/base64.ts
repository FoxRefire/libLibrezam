const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'

export function encodeBase64(bytes: Uint8Array): string {
    let output = ''
    for (let index = 0; index < bytes.length; index += 3) {
        const first = bytes[index]
        const second = index + 1 < bytes.length ? bytes[index + 1] : 0
        const third = index + 2 < bytes.length ? bytes[index + 2] : 0
        const packed = (first << 16) | (second << 8) | third
        output += ALPHABET[(packed >> 18) & 63]
        output += ALPHABET[(packed >> 12) & 63]
        output += index + 1 < bytes.length ? ALPHABET[(packed >> 6) & 63] : '='
        output += index + 2 < bytes.length ? ALPHABET[packed & 63] : '='
    }
    return output
}

function alphabetIndex(character: string): number {
    if (character === '=') return 0
    const value = ALPHABET.indexOf(character)
    if (value < 0) throw new Error('Invalid base64')
    return value
}

export function decodeBase64(value: string): Uint8Array {
    const clean = value.replace(/\s/g, '')
    if (clean.length === 0 || clean.length % 4 !== 0) throw new Error('Invalid base64')
    const padding = clean.endsWith('==') ? 2 : clean.endsWith('=') ? 1 : 0
    const output = new Uint8Array((clean.length / 4) * 3 - padding)
    let offset = 0
    for (let index = 0; index < clean.length; index += 4) {
        const packed = (alphabetIndex(clean[index]) << 18)
            | (alphabetIndex(clean[index + 1]) << 12)
            | (alphabetIndex(clean[index + 2]) << 6)
            | alphabetIndex(clean[index + 3])
        output[offset++] = (packed >> 16) & 255
        if (offset < output.length) output[offset++] = (packed >> 8) & 255
        if (offset < output.length) output[offset++] = packed & 255
    }
    return output
}
