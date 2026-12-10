import type { BackendName } from './types.js'

export const BACKEND_LABELS: Record<BackendName, string> = {
    shazam: 'Shazam',
    audd: 'AudD',
    acr: 'ACRCloud',
    tencent: 'Tencent',
    netease: 'Netease',
    kugou: 'Kugou'
}

export class RecognitionError extends Error {
    readonly backend: string

    constructor(backend: string, message: string, options?: { cause?: unknown }) {
        super(message, options)
        this.name = 'RecognitionError'
        this.backend = backend
    }
}

export function backendLabel(backend: string): string {
    return BACKEND_LABELS[backend as BackendName] ?? backend
}
