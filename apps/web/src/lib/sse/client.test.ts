import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SseClient, type ConnectionState } from './client';

class FakeEventSource {
  static instances: FakeEventSource[] = [];
  onopen: (() => void) | null = null;
  onerror: (() => void) | null = null;
  closed = false;
  private listeners = new Map<string, Array<(event: { data: string }) => void>>();

  constructor(public readonly url: string) {
    FakeEventSource.instances.push(this);
  }

  addEventListener(type: string, listener: (event: { data: string }) => void): void {
    const list = this.listeners.get(type) ?? [];
    list.push(listener);
    this.listeners.set(type, list);
  }

  close(): void {
    this.closed = true;
  }

  emitRaw(type: string, raw: string): void {
    for (const listener of this.listeners.get(type) ?? []) listener({ data: raw });
  }

  emit(type: string, payload: unknown): void {
    this.emitRaw(type, JSON.stringify(payload));
  }
}

function setup() {
  const states: ConnectionState[] = [];
  const events: unknown[] = [];
  const resync: number[] = [];
  const order: string[] = [];
  const client = new SseClient('/api/events/room-1', {
    onEvent: (event) => {
      events.push(event);
      order.push('event');
    },
    onState: (state) => {
      states.push(state);
      order.push(`state:${state}`);
    },
    onResync: (cursor) => resync.push(cursor),
  });
  return { client, states, events, resync, order };
}

beforeEach(() => {
  FakeEventSource.instances = [];
  vi.useFakeTimers();
  vi.spyOn(Math, 'random').mockReturnValue(0);
  vi.stubGlobal('EventSource', FakeEventSource);
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe('SseClient connection state', () => {
  it('starts in connecting state and becomes live on open', () => {
    const { client, states } = setup();
    client.connect();
    expect(FakeEventSource.instances).toHaveLength(1);
    expect(FakeEventSource.instances[0]?.url).toBe('/api/events/room-1');
    expect(states).toEqual(['connecting']);

    FakeEventSource.instances[0]?.onopen?.();
    expect(states).toEqual(['connecting', 'live']);
  });

  it('reports offline on error, closes the source and reconnects with backoff', () => {
    const { client, states } = setup();
    client.connect();
    const first = FakeEventSource.instances[0]!;
    first.onopen?.();
    first.onerror?.();
    expect(states[states.length - 1]).toBe('offline');
    expect(first.closed).toBe(true);

    // attempt 0 → 500ms (jitter mocked to 0)
    vi.advanceTimersByTime(499);
    expect(FakeEventSource.instances).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(FakeEventSource.instances).toHaveLength(2);
    expect(states[states.length - 1]).toBe('offline');

    // the retry succeeds
    FakeEventSource.instances[1]?.onopen?.();
    expect(states[states.length - 1]).toBe('live');

    // a fresh error after a successful open restarts the backoff at 500ms
    FakeEventSource.instances[1]?.onerror?.();
    vi.advanceTimersByTime(500);
    expect(FakeEventSource.instances).toHaveLength(3);
  });

  it('doubles the delay for consecutive failures', () => {
    const { client } = setup();
    client.connect();
    FakeEventSource.instances[0]?.onerror?.(); // attempt 0 → 500ms
    vi.advanceTimersByTime(500);
    expect(FakeEventSource.instances).toHaveLength(2);

    FakeEventSource.instances[1]?.onerror?.(); // attempt 1 → 1000ms
    vi.advanceTimersByTime(500);
    expect(FakeEventSource.instances).toHaveLength(2);
    vi.advanceTimersByTime(500);
    expect(FakeEventSource.instances).toHaveLength(3);
  });

  it('stops retrying after close()', () => {
    const { client } = setup();
    client.connect();
    FakeEventSource.instances[0]?.onerror?.();
    client.close();
    vi.advanceTimersByTime(60_000);
    expect(FakeEventSource.instances).toHaveLength(1);
  });

  it('treats any received frame as proof the stream is live, before dispatching it', () => {
    const { client, states, events, order } = setup();
    client.connect();
    FakeEventSource.instances[0]?.emit('capture', { type: 'capture', request: { id: 'r1' } });
    expect(events).toHaveLength(1);
    expect(states[states.length - 1]).toBe('live');
    expect(order.slice(-2)).toEqual(['state:live', 'event']);
  });

  it('handles ping and resync frames without emitting a capture event', () => {
    const { client, states, events, resync } = setup();
    client.connect();
    const source = FakeEventSource.instances[0]!;
    source.emit('ping', {});
    expect(states[states.length - 1]).toBe('live');
    source.emit('resync', { cursor: 42 });
    expect(resync).toEqual([42]);
    expect(events).toEqual([]);
  });

  it('ignores malformed frames without throwing or dispatching an event', () => {
    const { client, events, states } = setup();
    client.connect();
    const source = FakeEventSource.instances[0]!;
    expect(() => source.emitRaw('capture', '{not-json')).not.toThrow();
    expect(events).toEqual([]);
    expect(states[states.length - 1]).toBe('live');
  });
});
