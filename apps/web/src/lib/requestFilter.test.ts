import { describe, expect, it } from 'vitest';
import { filterRequests } from './requestFilter';

interface Row {
  id: string;
  method: string;
  path: string;
}

const ROWS: Row[] = [
  { id: '1', method: 'POST', path: '/api/review/session-11-check' },
  { id: '2', method: 'GET', path: '/health/ping' },
  { id: '3', method: 'POST', path: '/stripe/invoice' },
  { id: '4', method: 'PUT', path: '/Order/123' },
];

describe('filterRequests', () => {
  it('returns every request when no filter is active', () => {
    expect(filterRequests(ROWS, { query: '', methods: [] }).map((r) => r.id)).toEqual(['1', '2', '3', '4']);
  });

  it('matches the path case-insensitively and keeps the original order', () => {
    expect(filterRequests(ROWS, { query: 'ORDER', methods: [] }).map((r) => r.id)).toEqual(['4']);
    expect(filterRequests(ROWS, { query: 'review/session', methods: [] }).map((r) => r.id)).toEqual(['1']);
    expect(filterRequests(ROWS, { query: 'missing', methods: [] })).toEqual([]);
  });

  it('filters by the checked HTTP methods', () => {
    expect(filterRequests(ROWS, { query: '', methods: ['POST'] }).map((r) => r.id)).toEqual(['1', '3']);
    expect(filterRequests(ROWS, { query: '', methods: ['GET', 'PUT'] }).map((r) => r.id)).toEqual(['2', '4']);
  });

  it('combines the path query with the method filter', () => {
    expect(filterRequests(ROWS, { query: 'review', methods: ['POST'] }).map((r) => r.id)).toEqual(['1']);
    expect(filterRequests(ROWS, { query: 'review', methods: ['GET'] })).toEqual([]);
  });

  it('does not mutate the input array', () => {
    const snapshot = [...ROWS];
    filterRequests(ROWS, { query: 'order', methods: ['PUT'] });
    expect(ROWS).toEqual(snapshot);
  });
});
