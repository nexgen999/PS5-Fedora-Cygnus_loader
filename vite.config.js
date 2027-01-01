import { defineConfig } from 'vite';

// Vite : interface web de Cygnus Loader.
// Le port 1420 est celui attendu par Tauri (devUrl).
export default defineConfig({
  clearScreen: false,
  server: {
    host: '0.0.0.0',
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**', '**/.refs/**'],
    },
  },
  build: {
    target: 'es2022',
    outDir: 'dist',
    emptyOutDir: true,
    chunkSizeWarningLimit: 1500,
  },
});
