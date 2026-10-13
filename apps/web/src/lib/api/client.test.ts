import { describe, expect, it, vi, afterEach } from 'vitest';
import { ApiError, api } from './client';

function mockEnvelope(status: number, body: unknown) {
  return vi.stubGlobal(
    'fetch',
    vi.fn().mockResolvedValue(
      new Response(JSON.stringify(body), {
        status,
        headers: { 'content-type': 'application/json' },
      }),
    ),
  );
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('api client envelope handling', () => {
  it('unwraps a success envelope', async () => {
    mockEnvelope(200, {
      success: true,
      data: { ok: true, db: 'up' },
      error: null,
      meta: { requestId: 'r1', timestamp: 't' },
    });
    const res = await api.health();
    expect(res.data.ok).toBe(true);
    expect(res.meta.requestId).toBe('r1');
  });

  it('throws a typed ApiError on failure envelopes', async () => {
    mockEnvelope(404, {
      success: false,
      data: null,
      error: { code: 'not_found', message: 'bin not found' },
      meta: { requestId: 'r2', timestamp: 't' },
    });
    await expect(api.getBin('nope')).rejects.toMatchObject({
      name: 'ApiError',
      code: 'not_found',
      status: 404,
    });
  });

  it('surfaces validation details', async () => {
    mockEnvelope(400, {
      success: false,
      data: null,
      error: {
        code: 'validation',
        message: 'invalid',
        details: [{ field: 'customSuffix', message: 'bad' }],
      },
      meta: { requestId: 'r3', timestamp: 't' },
    });
    const err = await api.createBin({ customSuffix: 'BAD' }).catch((e) => e);
    expect(err).toBeInstanceOf(ApiError);
    expect(err.details[0].field).toBe('customSuffix');
  });
});
