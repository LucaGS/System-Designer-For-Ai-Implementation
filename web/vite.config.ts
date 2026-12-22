import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [svelte()],
  server: {
    proxy: { '/api': 'http://localhost:8080', '/mcp': 'http://localhost:8080' },
    // The example design lives in the docs folder next to this one.
    fs: { allow: ['..'] },
  },
});
