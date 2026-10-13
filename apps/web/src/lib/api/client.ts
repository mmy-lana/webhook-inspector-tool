import type {
  ApiResponseEnvelope,
  Bin,
  CapturedRequest,
  CreateBinInput,
  CurlExport,
  HealthStatus,
  PatchBinInput,
  ReplayInput,
  ReplayResult,
  RequestSummary,
} from '@webhook-inspector/shared';

export class ApiError extends Error {
  constructor(
    public code: string,
    message: string,
    public status: number,
    public details?: { field: string; message: string }[],
  ) {
    super(message);
    this.name = 'ApiError';
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<{ data: T; meta: ApiResponseEnvelope<T>['meta'] }> {
  const res = await fetch(path, init);
  let body: ApiResponseEnvelope<T> | null = null;
  try {
    body = (await res.json()) as ApiResponseEnvelope<T>;
  } catch {
    // 204s and non-JSON errors
  }
  if (!res.ok || !body || !body.success) {
    const err = body?.error;
    throw new ApiError(
      err?.code ?? 'internal',
      err?.message ?? `Request failed with status ${res.status}`,
      res.status,
      err?.details,
    );
  }
  return { data: body.data as T, meta: body.meta };
}

export const api = {
  health: () => request<HealthStatus>('/api/health'),

  createBin: (input: CreateBinInput = {}) =>
    request<Bin>('/api/bins', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(input),
    }),

  listBins: async (page = 1, limit = 50) => {
    const res = await request<{ bins: Bin[]; page: number; limit: number; total: number }>(
      `/api/bins?page=${page}&limit=${limit}`,
    );
    return { data: res.data.bins, meta: res.meta };
  },

  getBin: (slug: string) => request<Bin>(`/api/bins/${encodeURIComponent(slug)}`),

  patchBin: (slug: string, input: PatchBinInput) =>
    request<Bin>(`/api/bins/${encodeURIComponent(slug)}`, {
      method: 'PATCH',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(input),
    }),

  deleteBin: (slug: string) =>
    fetch(`/api/bins/${encodeURIComponent(slug)}`, { method: 'DELETE' }).then((r) => {
      if (!r.ok) throw new ApiError('internal', `delete failed (${r.status})`, r.status);
    }),

  clearBin: (slug: string) =>
    request<{ deleted: number }>(`/api/bins/${encodeURIComponent(slug)}/clear`, { method: 'POST' }),

  listRequests: (
    slug: string,
    opts: { after?: number; limit?: number; method?: string; q?: string } = {},
  ) => {
    const params = new URLSearchParams();
    if (opts.after !== undefined) params.set('after', String(opts.after));
    if (opts.limit !== undefined) params.set('limit', String(opts.limit));
    if (opts.method) params.set('method', opts.method);
    if (opts.q) params.set('q', opts.q);
    return request<RequestSummary[]>(
      `/api/bins/${encodeURIComponent(slug)}/requests?${params.toString()}`,
    );
  },

  getRequest: (id: string) => request<CapturedRequest>(`/api/requests/${encodeURIComponent(id)}`),

  deleteRequest: (id: string) =>
    fetch(`/api/requests/${encodeURIComponent(id)}`, { method: 'DELETE' }).then((r) => {
      if (!r.ok) throw new ApiError('internal', `delete failed (${r.status})`, r.status);
    }),

  replay: (id: string, input: ReplayInput) =>
    request<ReplayResult>(`/api/requests/${encodeURIComponent(id)}/replay`, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(input),
    }),

  curlExport: (id: string) =>
    request<CurlExport>(`/api/requests/${encodeURIComponent(id)}/curl`),
};
