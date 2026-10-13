/**
 * Global runes-based stores (Svelte 5). Live feed state, selection,
 * SSE connection state, and toasts.
 */
import type { RequestSummary } from '@webhook-inspector/shared';
import type { ConnectionState } from '../sse/client';

export interface Toast {
  id: number;
  kind: 'ok' | 'err' | 'warn';
  message: string;
}

let toastSeq = 0;

export const toasts = $state<{ items: Toast[] }>({ items: [] });

export function pushToast(kind: Toast['kind'], message: string): void {
  const id = ++toastSeq;
  toasts.items.push({ id, kind, message });
  setTimeout(() => {
    const idx = toasts.items.findIndex((t) => t.id === id);
    if (idx >= 0) toasts.items.splice(idx, 1);
  }, 3500);
}

export function dismissToast(id: number): void {
  const idx = toasts.items.findIndex((t) => t.id === id);
  if (idx >= 0) toasts.items.splice(idx, 1);
}

export const feed = $state<{
  requests: RequestSummary[];
  selectedId: string | null;
  connection: ConnectionState;
  lastSeq: number;
  paused: boolean;
  pendingNew: number;
}>({
  requests: [],
  selectedId: null,
  connection: 'connecting',
  lastSeq: 0,
  paused: false,
  pendingNew: 0,
});

export function resetFeed(): void {
  feed.requests = [];
  feed.selectedId = null;
  feed.lastSeq = 0;
  feed.paused = false;
  feed.pendingNew = 0;
}

export function upsertRequest(summary: RequestSummary): void {
  const existing = feed.requests.findIndex((r) => r.id === summary.id);
  if (existing >= 0) {
    feed.requests[existing] = summary;
    return;
  }
  if (summary.seq > feed.lastSeq) feed.lastSeq = summary.seq;
  if (feed.paused) {
    feed.pendingNew += 1;
    // Keep newest visible ordering by seq once unpaused.
    feed.requests.unshift(summary);
  } else {
    feed.requests.unshift(summary);
  }
}

export function removeRequest(id: string): void {
  const idx = feed.requests.findIndex((r) => r.id === id);
  if (idx >= 0) feed.requests.splice(idx, 1);
  if (feed.selectedId === id) feed.selectedId = null;
}

export function clearFeed(): void {
  feed.requests = [];
  feed.selectedId = null;
  feed.pendingNew = 0;
}

export function sortFeedBySeq(): void {
  feed.requests.sort((a, b) => b.seq - a.seq);
}
