import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';

const API_TARGET = 'http://127.0.0.1:8112';

type ProxyResponse = { headers: Record<string, string | string[] | undefined> };
type ProxyWithProxyRes = {
  on(event: 'proxyRes', listener: (proxyRes: ProxyResponse) => void): void;
};

export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  server: {
    port: 5112,
    strictPort: true,
    proxy: {
      // JSON API — standard proxying.
      '/api': {
        target: API_TARGET,
        changeOrigin: true,
      },
      // SSE — must not be buffered or compressed so frames stream live.
      '/sse': {
        target: API_TARGET,
        changeOrigin: true,
        // rewrite /sse/* to the backend /api/events/* surface is not needed:
        // we call /api/events directly (proxied above). Keep this entry for
        // any future /sse-prefixed stream endpoints.
        configure: (proxy) => {
          (proxy as unknown as ProxyWithProxyRes).on('proxyRes', (proxyRes) => {
            proxyRes.headers['x-accel-buffering'] = 'no';
            proxyRes.headers['cache-control'] = 'no-cache';
          });
        },
      },
    },
  },
  build: {
    outDir: 'dist',
    target: 'es2022',
  },
});
