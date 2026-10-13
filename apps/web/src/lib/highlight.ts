/** JSON syntax-highlighting tokenizer (specs/02 §5): maps serialized JSON to
 * token classes without any heavy dependency. */
export type JsonTokenKind = 'key' | 'string' | 'number' | 'boolean' | 'null' | 'punct';

export interface JsonToken {
  kind: JsonTokenKind;
  text: string;
}

/** Tokenize a JSON string (pretty or compact) into colored spans. */
export function tokenizeJson(source: string): JsonToken[] {
  const tokens: JsonToken[] = [];
  let i = 0;
  const push = (kind: JsonTokenKind, text: string) => {
    const last = tokens[tokens.length - 1];
    if (last && last.kind === kind) last.text += text;
    else tokens.push({ kind, text });
  };

  let inString = false;
  let stringStart = -1;

  while (i < source.length) {
    const ch = source[i];
    if (inString) {
      if (ch === '\\') {
        i += 2;
        continue;
      }
      if (ch === '"') {
        // A string is a key iff the next non-whitespace char is a colon.
        let j = i + 1;
        while (j < source.length && /\s/.test(source[j])) j += 1;
        const isKey = source[j] === ':';
        push(isKey ? 'key' : 'string', source.slice(stringStart, i + 1));
        inString = false;
        i += 1;
        continue;
      }
      i += 1;
      continue;
    }
    if (ch === '"') {
      inString = true;
      stringStart = i;
      i += 1;
      continue;
    }
    if (/[{}\[\],:]/.test(ch)) {
      push('punct', ch);
      i += 1;
      continue;
    }
    if (/\s/.test(ch)) {
      push('punct', ch);
      i += 1;
      continue;
    }
    const rest = source.slice(i);
    const numMatch = rest.match(/^-?\d+(\.\d+)?([eE][+-]?\d+)?/);
    if (numMatch && numMatch.index === 0) {
      push('number', numMatch[0]);
      i += numMatch[0].length;
      continue;
    }
    if (rest.startsWith('true') || rest.startsWith('false')) {
      push('boolean', rest.startsWith('true') ? 'true' : 'false');
      i += rest.startsWith('true') ? 4 : 5;
      continue;
    }
    if (rest.startsWith('null')) {
      push('null', 'null');
      i += 4;
      continue;
    }
    push('punct', ch);
    i += 1;
  }
  return tokens;
}

export const TOKEN_CLASS: Record<JsonTokenKind, string> = {
  key: 'tok-key',
  string: 'tok-string',
  number: 'tok-number',
  boolean: 'tok-boolean',
  null: 'tok-null',
  punct: 'tok-punct',
};

/** Pretty-print JSON if under the auto-format size threshold (256 KiB). */
export function shouldAutoFormat(json: unknown, rawSizeBytes: number): boolean {
  return json !== null && rawSizeBytes <= 256 * 1024;
}

/** Relative time like `12s ago` from an RFC 3339 timestamp. */
export function relativeTime(rfc3339: string, now: Date = new Date()): string {
  const then = new Date(rfc3339).getTime();
  if (Number.isNaN(then)) return rfc3339;
  const diff = Math.max(0, now.getTime() - then);
  const s = Math.floor(diff / 1000);
  if (s < 5) return 'just now';
  if (s < 60) return `${s}s ago`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m ago`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h}h ago`;
  const d = Math.floor(h / 24);
  return `${d}d ago`;
}

/** Human-readable byte size. */
export function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KiB`;
  return `${(n / (1024 * 1024)).toFixed(2)} MiB`;
}
