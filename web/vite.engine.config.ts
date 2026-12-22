import { defineConfig } from 'vite';

// Builds the file that the server runs, see src/engine.ts.
export default defineConfig({
  publicDir: false,
  build: {
    outDir: 'dist-engine',
    lib: { entry: 'src/engine.ts', formats: ['iife'], name: 'unused', fileName: () => 'engine.js' },
    target: 'es2023',
  },
});
