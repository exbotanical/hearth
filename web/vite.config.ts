import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'

// The address that `hearth serve` listens on by default.
const hearth = 'http://127.0.0.1:8340'

export default defineConfig({
  plugins: [vue()],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
  },
  server: {
    host: '127.0.0.1',
    port: 5173,
    strictPort: true,
    proxy: {
      // The server answers only its own Host and, for a toggle, its own Origin.
      '/api': { target: hearth, changeOrigin: true, headers: { origin: hearth } },
    },
  },
  preview: {
    host: '127.0.0.1',
    port: 4173,
    strictPort: true,
  },
  test: {
    environment: 'happy-dom',
    include: ['test/**/*.test.ts'],
    // The contrast test reads the token stylesheet, which Vitest otherwise empties.
    css: { include: [/\/styles\/tokens\.css/] },
    coverage: {
      provider: 'v8',
      include: ['src/**/*.{ts,vue}'],
      exclude: ['src/main.ts', 'src/env.d.ts'],
      thresholds: { lines: 90 },
    },
  },
})
