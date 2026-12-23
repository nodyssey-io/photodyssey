import react from '@vitejs/plugin-react';
import { gzipSync } from 'node:zlib';
import type { Plugin } from 'vite';
import { configDefaults, defineConfig } from 'vitest/config';

/** In development, the addresses of shares are served by their own page. */
function sharePage(): Plugin {
  return {
    name: 'photodyssey-share-page',
    configureServer(server) {
      server.middlewares.use((request, _response, next) => {
        if (request.url?.startsWith('/share/')) request.url = '/share.html';
        next();
      });
    },
  };
}

/** What must never reach a guest's browser, and how it would show. */
const NOT_FOR_GUESTS: [string, (code: string, modules: readonly string[]) => boolean][] = [
  ['the admin API', (code) => code.includes('/api/admin')],
  ['CodeMirror', (_, modules) => modules.some((module) => module.includes('@codemirror'))],
];

/** Fails the guest build if it holds anything of the admin's, and tells the size of each build. */
function checkBundle(guest: boolean): Plugin {
  return {
    name: 'photodyssey-check-bundle',
    apply: 'build',
    generateBundle(_, bundle) {
      let size = 0;
      let compressed = 0;
      for (const output of Object.values(bundle)) {
        const code = output.type === 'chunk' ? output.code : String(output.source);
        if (!/\.(js|css)$/.test(output.fileName)) continue;
        size += Buffer.byteLength(code);
        compressed += gzipSync(code).length;
        if (!guest || output.type !== 'chunk') continue;
        for (const [what, found] of NOT_FOR_GUESTS) {
          if (found(code, output.moduleIds)) {
            this.error(`The guest bundle holds ${what}: ${output.fileName}`);
          }
        }
      }
      const kilobytes = (bytes: number) => `${(bytes / 1000).toFixed(1)} kB`;
      this.info(
        `${guest ? 'Guest' : 'Admin'} scripts and styles: ${kilobytes(size)}, ` +
          `${kilobytes(compressed)} compressed`,
      );
    },
  };
}

// Two builds into one directory, `--mode share` being the guest's: built apart, they share no
// file, so that nothing of the admin's can come along.
export default defineConfig(({ mode }) => ({
  plugins: [react(), sharePage(), checkBundle(mode === 'share')],
  build: mode === 'share' ? { emptyOutDir: false, rolldownOptions: { input: 'share.html' } } : {},
  server: {
    port: 5173,
    strictPort: true,
    proxy: {
      // The backend compares the Origin header with its admin base URL, so the proxy
      // must leave the request as the browser sent it.
      '/api': { target: 'http://127.0.0.1:8080', changeOrigin: false },
    },
  },
  test: {
    environment: 'jsdom',
    exclude: [...configDefaults.exclude, 'end-to-end/**'],
    env: { TZ: 'Europe/Paris' },
    setupFiles: ['./testing/setup.ts'],
    restoreMocks: true,
    testTimeout: 15000,
  },
}));
