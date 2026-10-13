/**
 * @webhook-inspector/shared — contract source of truth for TypeScript.
 * Mirrored on the Rust side with serde `rename_all = "camelCase"` structs.
 */

export type BodyEncoding = 'utf8' | 'base64' | 'none';

export type ErrorCode =
  | 'not_found'
  | 'validation'
  | 'rate_limited'
  | 'payload_too_large'
  | 'gone'
  | 'internal';

export interface FieldIssue {
  field: string;
  message: string;
}

export interface ApiError {
  code: ErrorCode;
  message: string;
  details?: FieldIssue[];
  retryAfterSecs?: number;
  limitBytes?: number;
}

export interface ApiResponseEnvelopeMeta {
  requestId: string;
  timestamp: string;
  cursor?: string;
  total?: number;
}

export interface ApiResponseEnvelope<T> {
  success: boolean;
  data: T | null;
  error: ApiError | null;
  meta: ApiResponseEnvelopeMeta;
}

export interface Bin {
  id: string;
  slug: string;
  name: string | null;
  createdAt: string;
  expiresAt: string | null;
  ttlSeconds: number;
  maxRequests: number;
  requestCount: number;
  isLocked: boolean;
  lastActivityAt: string | null;
  captureUrl?: string;
}

export interface RequestSummary {
  id: string;
  binId: string;
  method: string;
  path: string;
  contentType: string | null;
  sizeBytes: number;
  bodyTruncated: boolean;
  sourceIp: string | null;
  receivedAt: string;
  seq: number;
  replayOf: string | null;
}

export interface CapturedRequest extends RequestSummary {
  query: Record<string, string[]>;
  headers: Record<string, string>;
  bodyEncoding: BodyEncoding;
  bodyText: string | null;
  bodyBase64: string | null;
  parsedJson: unknown | null;
  parsedForm: Record<string, string[]> | null;
}

export interface CreateBinInput {
  name?: string;
  ttlSeconds?: number;
  maxRequests?: number;
  customSuffix?: string;
}

export interface PatchBinInput {
  name?: string;
  isLocked?: boolean;
  ttlSeconds?: number;
  maxRequests?: number;
}

export interface HeaderPair {
  name: string;
  value: string;
}

export interface ReplayInput {
  targetUrl: string;
  method?: string;
  headerOverrides?: HeaderPair[];
  dropHeaders?: string[];
  bodyOverride?: string;
}

export interface ReplayResult {
  requestId: string;
  targetUrl: string;
  status: number;
  durationMs: number;
  responseHeaders: Record<string, string>;
  responseBodyPreview: string;
  error: string | null;
}

export interface CurlExport {
  command: string;
}

export type SseEvent =
  | { type: 'capture'; binId: string; request: RequestSummary }
  | { type: 'bin-cleared'; binId: string }
  | { type: 'bin-expired'; binId: string }
  | { type: 'ping' };

export type CaptureDisposition =
  | 'stored'
  | 'stored-truncated'
  | 'rejected-rate-limited'
  | 'rejected-gone';

export interface HealthStatus {
  ok: boolean;
  db: 'up' | 'down';
}

/** Limits mirrored from the backend (specs/01 §3, specs/03 §1). */
export const LIMITS = {
  minTtlSeconds: 60,
  maxTtlSeconds: 604_800,
  defaultTtlSeconds: 86_400,
  minMaxRequests: 1,
  maxMaxRequests: 5000,
  defaultMaxRequests: 500,
  maxBodyBytes: 10 * 1024 * 1024,
  defaultBodyLimitBytes: 2 * 1024 * 1024,
  replayAndBinCreateMaxBytes: 64 * 1024,
  maxRowsPerBin: 5000,
} as const;

const SLUG_SUFFIX_RE = /^[a-z0-9-]{3,32}$/;

export function isValidCustomSuffix(suffix: string): boolean {
  return SLUG_SUFFIX_RE.test(suffix);
}

export interface ValidationResult<T> {
  ok: boolean;
  value?: T;
  issues: FieldIssue[];
}

/** Server-mirrored validation for bin creation input. */
export function validateCreateBinInput(
  input: unknown,
): ValidationResult<Required<Pick<CreateBinInput, 'ttlSeconds' | 'maxRequests'>> & CreateBinInput> {
  const issues: FieldIssue[] = [];
  const raw = (input ?? {}) as Record<string, unknown>;
  const out: CreateBinInput = {};

  if (raw.name !== undefined && raw.name !== null) {
    if (typeof raw.name !== 'string' || raw.name.trim().length === 0 || raw.name.length > 120) {
      issues.push({ field: 'name', message: 'name must be a non-empty string of at most 120 chars' });
    } else {
      out.name = raw.name.trim();
    }
  }

  let ttl: number = LIMITS.defaultTtlSeconds;
  if (raw.ttlSeconds !== undefined && raw.ttlSeconds !== null) {
    const n = Number(raw.ttlSeconds);
    if (!Number.isInteger(n) || n < LIMITS.minTtlSeconds || n > LIMITS.maxTtlSeconds) {
      issues.push({
        field: 'ttlSeconds',
        message: `ttlSeconds must be an integer between ${LIMITS.minTtlSeconds} and ${LIMITS.maxTtlSeconds}`,
      });
    } else {
      ttl = n;
    }
  }

  let maxRequests: number = LIMITS.defaultMaxRequests;
  if (raw.maxRequests !== undefined && raw.maxRequests !== null) {
    const n = Number(raw.maxRequests);
    if (!Number.isInteger(n) || n < LIMITS.minMaxRequests || n > LIMITS.maxMaxRequests) {
      issues.push({
        field: 'maxRequests',
        message: `maxRequests must be an integer between ${LIMITS.minMaxRequests} and ${LIMITS.maxMaxRequests}`,
      });
    } else {
      maxRequests = n;
    }
  }

  if (raw.customSuffix !== undefined && raw.customSuffix !== null) {
    if (typeof raw.customSuffix !== 'string' || !isValidCustomSuffix(raw.customSuffix)) {
      issues.push({
        field: 'customSuffix',
        message: 'customSuffix must match [a-z0-9-]{3,32}',
      });
    } else {
      out.customSuffix = raw.customSuffix;
    }
  }

  if (issues.length > 0) return { ok: false, issues };
  return { ok: true, value: { ...out, ttlSeconds: ttl, maxRequests }, issues: [] };
}

/** Server-mirrored validation for replay input. */
export function validateReplayInput(input: unknown): ValidationResult<ReplayInput> {
  const issues: FieldIssue[] = [];
  const raw = (input ?? {}) as Record<string, unknown>;
  const out: ReplayInput = { targetUrl: '' };

  if (typeof raw.targetUrl !== 'string' || !/^https?:\/\//i.test(raw.targetUrl)) {
    issues.push({ field: 'targetUrl', message: 'targetUrl is required and must be http(s)' });
  } else if (raw.targetUrl.length > 2048) {
    issues.push({ field: 'targetUrl', message: 'targetUrl exceeds 2048 chars' });
  } else {
    out.targetUrl = raw.targetUrl;
  }

  if (raw.method !== undefined && raw.method !== null) {
    const m = String(raw.method).toUpperCase();
    if (!/^[A-Z]{1,10}$/.test(m)) {
      issues.push({ field: 'method', message: 'method must be a valid HTTP verb' });
    } else {
      out.method = m;
    }
  }

  if (raw.headerOverrides !== undefined) {
    if (!Array.isArray(raw.headerOverrides)) {
      issues.push({ field: 'headerOverrides', message: 'headerOverrides must be an array' });
    } else {
      out.headerOverrides = raw.headerOverrides.map((h) => ({
        name: String((h as HeaderPair)?.name ?? ''),
        value: String((h as HeaderPair)?.value ?? ''),
      }));
    }
  }

  if (raw.dropHeaders !== undefined) {
    if (!Array.isArray(raw.dropHeaders)) {
      issues.push({ field: 'dropHeaders', message: 'dropHeaders must be an array' });
    } else {
      out.dropHeaders = raw.dropHeaders.map(String);
    }
  }

  if (raw.bodyOverride !== undefined && raw.bodyOverride !== null) {
    if (typeof raw.bodyOverride !== 'string') {
      issues.push({ field: 'bodyOverride', message: 'bodyOverride must be a string (utf8 only)' });
    } else {
      out.bodyOverride = raw.bodyOverride;
    }
  }

  if (issues.length > 0) return { ok: false, issues };
  return { ok: true, value: out, issues: [] };
}
