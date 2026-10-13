/** Minimal hash-based SPA router (SvelteKit-free, per ARCHITECTURE.md). */

export type Route =
  | { name: 'home' }
  | { name: 'bin'; slug: string; requestId: string | null }
  | { name: 'not-found' };

export function parseHash(hash: string): Route {
  const raw = hash.replace(/^#/, '');
  if (raw === '' || raw === '/') return { name: 'home' };
  const [path, query = ''] = raw.split('?');
  const params = new URLSearchParams(query);
  const binMatch = path.match(/^\/bin\/([A-Za-z0-9-]+)$/);
  if (binMatch) {
    return { name: 'bin', slug: binMatch[1], requestId: params.get('r') };
  }
  return { name: 'not-found' };
}

export const route = $state<{ current: Route }>({ current: parseHash(location.hash) });

export function navigate(hash: string): void {
  location.hash = hash;
}

export function initRouter(): () => void {
  const onHashChange = () => {
    route.current = parseHash(location.hash);
  };
  window.addEventListener('hashchange', onHashChange);
  onHashChange();
  return () => window.removeEventListener('hashchange', onHashChange);
}
