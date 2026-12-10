import { RecognitionError, backendLabel } from './errors.js'

export async function readJson(response: Response, backend: string): Promise<unknown> {
    const text = await response.text()
    if (!response.ok) {
        throw new RecognitionError(backend, `${backendLabel(backend)} recognition failed (${response.status})`)
    }
    const trimmed = text.trim()
    const payload = trimmed.startsWith('?(') && trimmed.endsWith(')')
        ? trimmed.slice(2, -1)
        : trimmed
    try {
        return JSON.parse(payload)
    } catch (error) {
        throw new RecognitionError(backend, `${backendLabel(backend)} returned invalid JSON`, { cause: error })
    }
}

export function requestInit(init: RequestInit, signal?: AbortSignal): RequestInit {
    return signal ? { ...init, signal } : init
}
