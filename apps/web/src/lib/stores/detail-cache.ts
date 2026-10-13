import type { CapturedRequest } from '@webhook-inspector/shared';

/** Runes-backed detail cache keyed by request id (specs/04 §1). */
const cache = new Map<string, CapturedRequest>();

export function getCachedRequest(id: string): CapturedRequest | undefined {
  return cache.get(id);
}

export function putCachedRequest(req: CapturedRequest): void {
  cache.set(req.id, req);
}

export function invalidateRequest(id: string): void {
  cache.delete(id);
}

export function invalidateAllRequests(): void {
  cache.clear();
}

/** Retry helper: 3 attempts, exponential backoff, for inspector fetches. */
export async function fetchWithRetry<T>(fn: () => Promise<T>, attempts = 3): Promise<T> {
  let lastErr: unknown;
  for (let i = 0; i < attempts; i += 1) {
    try {
      return await fn();
    } catch (e) {
      lastErr = e;
      if (i < attempts - 1) {
        await new Promise((r) => setTimeout(r, 500 * 2 ** i));
      }
    }
  }
  throw lastErr;
}
