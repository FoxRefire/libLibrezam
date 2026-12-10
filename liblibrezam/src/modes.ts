import { RecognitionError } from './errors.js'
import type { BackendName, MatchMode } from './types.js'

export function resolveMode(mode: string | undefined, backend: BackendName): MatchMode {
    if (mode === undefined) return 'both'
    if (mode === 'original' || mode === 'humming' || mode === 'both') return mode
    throw new RecognitionError(backend, `Unsupported mode "${mode}". Use "original", "humming", or "both".`)
}
