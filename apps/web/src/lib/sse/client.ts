import type { SseEvent } from '@webhook-inspector/shared';

export type ConnectionState = 'live' | 'connecting' | 'offline';

/**
 * EventSource wrapper with exponential backoff reconnect. `onResync` fires
 * when the server reports missed frames (Lagged) — the consumer heals by
 * refetching from the provided seq cursor.
 */
export class SseClient {
  private source: EventSource | null = null;
  private attempt = 0;
  private stopped = false;
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor(
    private url: string,
    private handlers: {
      onEvent: (event: SseEvent) => void;
      onState: (state: ConnectionState) => void;
      onResync?: (cursor: number) => void;
    },
  ) {}

  connect(): void {
    this.stopped = false;
    this.open();
  }

  private open(): void {
    if (this.stopped) return;
    this.handlers.onState(this.attempt === 0 ? 'connecting' : 'offline');
    this.source = new EventSource(this.url);

    this.source.onopen = () => {
      this.attempt = 0;
      this.handlers.onState('live');
    };

    this.source.onerror = () => {
      this.source?.close();
      this.source = null;
      if (this.stopped) return;
      this.handlers.onState('offline');
      const delay = Math.min(30000, 500 * 2 ** this.attempt) + Math.random() * 250;
      this.attempt += 1;
      this.timer = setTimeout(() => this.open(), delay);
    };

    for (const type of ['capture', 'bin-cleared', 'bin-expired', 'ping', 'resync'] as const) {
      this.source.addEventListener(type, (e) => {
        try {
          if (type === 'resync') {
            const data = JSON.parse((e as MessageEvent).data) as { cursor: number };
            this.handlers.onResync?.(data.cursor ?? 0);
            return;
          }
          if (type === 'ping') {
            this.handlers.onState('live');
            return;
          }
          // Any frame proves the stream is open. Behind a reverse proxy the
          // EventSource `open` event can arrive only when the first bytes are
          // flushed, so the first event is also a reliable "we are live" signal.
          this.handlers.onState('live');
          this.handlers.onEvent(JSON.parse((e as MessageEvent).data) as SseEvent);
        } catch {
          // malformed frame — ignore, next frames heal via cursor
        }
      });
    }
  }

  close(): void {
    this.stopped = true;
    if (this.timer) clearTimeout(this.timer);
    this.source?.close();
    this.source = null;
  }
}
