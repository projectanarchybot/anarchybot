import { defineConfig } from '@playwright/test'

export default defineConfig({
  testDir: 'tests',
  fullyParallel: true,
  forbidOnly: true,
  timeout: 20_000,
  reporter: [['list']],
  use: {
    baseURL: 'http://127.0.0.1:4173',
    channel: 'chrome',
    locale: 'pt-BR',
    timezoneId: 'America/Sao_Paulo',
    viewport: { width: 1440, height: 900 },
    trace: 'retain-on-failure',
  },
  projects: [
    { name: 'screen', testIgnore: 'speed.spec.ts' },
    // Alone, after the others, so that nothing else competes for the machine.
    { name: 'speed', testMatch: 'speed.spec.ts', dependencies: ['screen'], fullyParallel: false },
  ],
  webServer: { command: 'npx vite preview --host 127.0.0.1 --port 4173 --strictPort', url: 'http://127.0.0.1:4173' },
})
