import react from '@vitejs/plugin-react';
import { configDefaults, defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [react()],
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
});
