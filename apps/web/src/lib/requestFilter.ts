/**
 * Pure filter used by the bin workspace feed.
 *
 * - `methods` empty means "all methods"; otherwise the request method must be
 *   one of the checked buckets exactly (the FilterBar checkboxes emit the same
 *   uppercase tokens the API stores).
 * - `query` is a case-insensitive substring match on the request path.
 */
export interface RequestFilterState {
  query: string;
  methods: readonly string[];
}

export function filterRequests<T extends { path: string; method: string }>(
  requests: readonly T[],
  filter: RequestFilterState,
): T[] {
  const query = filter.query.toLowerCase();
  return requests.filter(
    (r) =>
      (filter.methods.length === 0 || filter.methods.includes(r.method)) &&
      (!query || r.path.toLowerCase().includes(query)),
  );
}
