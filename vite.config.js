import { defineConfig } from 'vite'

export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    rollupOptions: { input: { settings: 'index.html', hud: 'hud.html' } },
  },
})
