import { describe, expect, it } from 'vitest';
import { tokenizeJson, relativeTime, formatBytes, shouldAutoFormat } from './highlight';

describe('tokenizeJson', () => {
  it('classifies keys, strings, numbers, booleans, null and punctuation', () => {
    const src = '{"name":"wi","n":42,"ok":true,"nope":null,"list":[1,2]}';
    const tokens = tokenizeJson(src);
    const kinds = Object.fromEntries(tokens.map((t) => [t.text.trim(), t.kind]));
    expect(kinds['"name"']).toBe('key');
    expect(kinds['"wi"']).toBe('string');
    expect(kinds['42']).toBe('number');
    expect(kinds['true']).toBe('boolean');
    expect(kinds['null']).toBe('null');
    expect(kinds['{']).toBe('punct');
    expect(kinds['"list"']).toBe('key');
    // string values are strings, keys are keys — even after colons
    expect(kinds['"1"']).toBeUndefined();
  });

  it('does not treat escaped quotes as string terminators', () => {
    const tokens = tokenizeJson('{"a":"x\\"y"}');
    const strings = tokens.filter((t) => t.kind === 'string').map((t) => t.text);
    expect(strings).toContain('"x\\"y"');
  });

  it('handles whitespace and nested structures without dropping text', () => {
    const src = '{\n  "a": [true, false]\n}';
    const joined = tokenizeJson(src)
      .map((t) => t.text)
      .join('');
    expect(joined).toBe(src);
  });
});

describe('relativeTime', () => {
  const now = new Date('2026-01-01T12:00:00Z');
  it('renders just now, seconds, minutes, hours, days', () => {
    expect(relativeTime('2026-01-01T11:59:59Z', now)).toBe('just now');
    expect(relativeTime('2026-01-01T11:59:30Z', now)).toBe('30s ago');
    expect(relativeTime('2026-01-01T11:30:00Z', now)).toBe('30m ago');
    expect(relativeTime('2026-01-01T09:00:00Z', now)).toBe('3h ago');
    expect(relativeTime('2025-12-30T12:00:00Z', now)).toBe('2d ago');
  });
  it('falls back to the raw string for invalid input', () => {
    expect(relativeTime('not-a-date', now)).toBe('not-a-date');
  });
});

describe('formatBytes', () => {
  it('formats B, KiB, MiB', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(2048)).toBe('2.0 KiB');
    expect(formatBytes(5 * 1024 * 1024)).toBe('5.00 MiB');
  });
});

describe('shouldAutoFormat', () => {
  it('skips auto-format above 256 KiB', () => {
    expect(shouldAutoFormat({ a: 1 }, 1024)).toBe(true);
    expect(shouldAutoFormat({ a: 1 }, 300 * 1024)).toBe(false);
    expect(shouldAutoFormat(null, 10)).toBe(false);
  });
});
